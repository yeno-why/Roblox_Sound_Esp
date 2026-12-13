include!(concat!(env!("OUT_DIR"), "/asm_blobs.rs"));
use pymem::{Pymem, protection, allocation};
use std::mem::offset_of;
use std::time::Instant;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

mod offsets;
mod overlay;
use overlay::{Color, Vector2};

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct shared_memory {
    pub enabled: bool,
    pub play: usize,
    pub get_world_cframe: usize,
    pub state: u32,
    pub sound: usize,
    pub cframe: usize,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct cframe {
    pub rotation: [f32; 9],
    pub position: [f32; 3],
    pub valid: bool,
}

#[repr(C)]
#[derive(Debug, Clone, Default)]
pub struct obj {
    pub position: [f32; 3],
    pub id: u64,
    pub time: u32,
}

const FOOTSTEP_IDS: &[u64] = &[
    135199351772007,  // Grass
    72504450511120,   // Sand
    71993454050055,   // Wood
    126633293005410,  // Ice
    88558897042877,   // Water
    84857544624630,   // Plaster
    110815306913053,  // ForceField
    110778355938527,  // Asphalt
    112364493161774,  // DiamondPlate
    134139493666023,  // Cobblestone
    112961355665842,  // Slate
    116684595373989,  // RoofShingles
    85341550881134,   // Climb
    114936610656850,  // Carpet
    92968464790499,   // Salt
    114022158100078,  // Granite
    109183204953914,  // Marble
    75826718893571,   // Snow
    116871995033739,  // Pavement
    100046690635370,  // Mud
    125952188604877,  // SmoothPlastic
    84387270630731,   // Basalt
    91260863683596,   // Metal
    113208735644606,  // Cardboard
    101027282350561,  // Concrete
    94395834188687,   // Pebble
];

fn world_to_screen(m: &[f32; 16], x: f32, y: f32, z: f32) -> Option<Vector2> {
    let w = m[12] * x + m[13] * y + m[14] * z + m[15];
    if w < 0.001 { return None };
    let size = overlay::GetSize();
    let (hx, hy) = ((size.x / 2.0), (size.y / 2.0));
    return Some(Vector2::new(hx + (m[0] * x + m[1] * y + m[2] * z + m[3]) / w * hx, hy - (m[4] * x + m[5] * y + m[6] * z + m[7]) / w * hy));
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    overlay::Init();
    let pm: Arc<Pymem> = Arc::new(Pymem::open_process_from_name("RobloxPlayerBeta.exe")?);
   
    let base: usize = pm.base_address()?;
    println!("base: {:#X}", base);

    let shlwapi = pm.module("shlwapi.dll")?; // the goat
    println!("shlwapi: {:#X}", shlwapi.base);

    let cf_addr = pm.allocate_ex(std::mem::size_of::<cframe>(), allocation::MEM_COMMIT | allocation::MEM_RESERVE, protection::PAGE_READWRITE)?;

    let sm: shared_memory = shared_memory {
        enabled: true,
        play: pm.read_ptr(base + offsets::SOUND_PLAY)?,
        get_world_cframe: pm.read_ptr(base + offsets::SOUND_GETWORLDCFRAME)?,
        state: 1,
        sound: 0,
        cframe: cf_addr,
    };

    let bytes: &[u8] = unsafe{ std::slice::from_raw_parts(&sm as *const shared_memory as *const u8, std::mem::size_of::<shared_memory>()) };
    let sm_addr = pm.allocate_ex(bytes.len(), allocation::MEM_COMMIT | allocation::MEM_RESERVE, protection::PAGE_READWRITE)?;
    pm.write_bytes(sm_addr, bytes)?;

    println!("shared memory: {:#?}", &sm);

    let mut shell: Vec<u8> = ASM_SOUND.to_vec();
    if let Some(pos) = shell.windows(8).position(|w: &[u8]| w == 0x1151721933u64.to_le_bytes()) {
        shell[pos..pos + 8].copy_from_slice(&(sm_addr as u64).to_le_bytes());
    }

    pm.suspend_thread(pm.main_thread_id()?)?;
    pm.with_protection(shlwapi.base + 0x1000, shell.len(), protection::PAGE_EXECUTE_READWRITE, |_| {
        return pm.write_bytes(shlwapi.base + 0x1000, &shell);
    })?;
    pm.resume_thread(pm.main_thread_id()?)?;

    println!("shell: {:#X}", shlwapi.base + 0x1000);

    pm.write_ptr(base + offsets::SOUND_PLAY, shlwapi.base + 0x1000)?;

    let visual_engine = pm.read_ptr(base+0x8d17838)?;

    let start = Instant::now();
    let objs: Arc<Mutex<Vec<obj>>> = Arc::new(Mutex::new(Vec::<obj>::new()));
    let running: Arc<AtomicBool> = Arc::new(AtomicBool::new(true));

    let worker = {
        let objs = objs.clone();
        let running = running.clone();
        let pm = pm.clone();
        thread::spawn(move || -> Result<(), String> {
            unsafe {
                while running.load(Ordering::Relaxed) {
                    let state: u32 = match pm.read::<u32>(sm_addr + offset_of!(shared_memory, state)) {Ok(v) => v, Err(_) => continue };
                    if state != 3 { continue }; // who needs a sleep?

                    let sound: usize = match pm.read::<usize>(sm_addr + offset_of!(shared_memory, sound)) {Ok(v) => v, Err(_) => continue };
                    let name_ptr = match pm.read::<usize>(sound + 0xb0) {Ok(v) => v, Err(_) => continue };
                    let id: u64 = match pm.read_string(name_ptr, 256) {Ok(s) => s, Err(_) => continue }.trim_start_matches("rbxassetid://").parse().unwrap_or(0);
                    println!("sound: {:#X}, {}", sound, id);

                    let cf: cframe = match pm.read::<cframe>(cf_addr) {Ok(v) => v, Err(_) => continue };
                    if cf.valid && FOOTSTEP_IDS.contains(&id) {
                        println!("pos: {:?}\nrot: {:?}", cf.position, cf.rotation);
                        objs.lock().unwrap().push(obj {
                            position: cf.position,
                            id,
                            time: start.elapsed().as_secs() as u32,
                        });
                    }

                    let _ = pm.write::<u32>(sm_addr + offset_of!(shared_memory, state), 1);
                }
            }
            return Ok(());
        })
    };

    unsafe {
        while overlay::Running() {
            let view_matrix = match pm.read::<[f32; 16]>(visual_engine + 0x1b0) {Ok(m) => m, Err(_) => continue };

            let now: u32 = start.elapsed().as_secs() as u32;
            let mut guard = objs.lock().unwrap();
            guard.retain(|v: &obj| now.saturating_sub(v.time) < 1);

            for v in guard.iter() {
                let Some(vec) = world_to_screen(&view_matrix, v.position[0], v.position[1], v.position[2]) else {continue};
                overlay::DrawOutlinedText("footstep", vec, 10, 0, Color::WHITE, Color::BLACK, 1, true);
            }
        }
    }

    running.store(false, Ordering::Relaxed);
    let _ = worker.join();

    return overlay::Shutdown();
}