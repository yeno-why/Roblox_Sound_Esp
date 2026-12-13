BITS 64

struc shared_memory
    .enabled: resb 1
    .pad0:    resb 7
    .play:    resq 1
    .get_world_cframe: resq 1
    .state:   resd 1
    .pad1:    resd 1
    .sound:   resq 1
    .cframe:  resq 1
endstruc

data:
    push rbx
    push rcx
    push rdx
    push r8
    push r9

    movabs rbx, 0x1151721933

    test byte [rbx + shared_memory.enabled], 1
    jz .return

    cmp byte [rbx + shared_memory.state], 1
    jne .return

    mov dword [rbx + shared_memory.state], 2
    mov [rbx + shared_memory.sound], rcx

    mov rdx, [rbx + shared_memory.cframe]
    sub rsp, 0x20
    call qword [rbx + shared_memory.get_world_cframe]
    add rsp, 0x20

    mov dword [rbx + shared_memory.state], 3

.loop:
    pause
    cmp dword [rbx + shared_memory.state], 1
    jne .loop

.return:
    mov r11, [rbx + shared_memory.play]
    pop r9
    pop r8
    pop rdx
    pop rcx
    pop rbx
    jmp r11