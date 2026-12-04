            ;-- entry0:
            ;-- segment.code_seg_200:
            0000:0c80     call  far 0x0000:0xffff                      ; RELOC 16  ; [00] -rwx segment size 4474 named code_seg_200
            0000:0c85     or    ax, ax
        ,=< 0000:0c87     jz    0xca3
        |   0000:0c89     push  di
        |   0000:0c8a     push  si
        |   0000:0c8b     push  es
        |   0000:0c8c     push  bx
        |   0000:0c8d     push  dx
        |   0000:0c8e     xor   ax, ax
        |   0000:0c90     push  ax
        |   0000:0c91     call  far 0x0000:0xffff
        |   0000:0c96     push  di
        |   0000:0c97     call  far 0x0000:0xffff
        |   0000:0c9c     or    ax, ax
       ,==< 0000:0c9e     jz    0xca3
       ||   0000:0ca0     call  0xca8
       ``-> 0000:0ca3     mov   ah, 0x4c                               ; 'L'
            0000:0ca5     int   0x21
            0000:0ca7     add   byte [di-0x75], dl
            0000:0caa     in    al, dx
            0000:0cab     sub   sp, 0x12
            0000:0cae     push  word [bp+0x0c]
            0000:0cb1     push  word [bp+0x0a]
            0000:0cb4     push  word [bp+0x08]
            0000:0cb7     push  word [bp+0x06]
            0000:0cba     push  word [bp+0x04]
            0000:0cbd     call  far 0x0049:0x0e9c                      ; 0x132c
            0000:0cc2     or    ax, ax
        ,=< 0000:0cc4     jnz   0xd39
        |   0000:0cc6     call  far 0x00d0:0x1754                      ; 0x2454
        |   0000:0ccb     sub   ax, ax
       ,==< 0000:0ccd     jmp   0xd55
       ||   0000:0cd0     cmp   word [bp-0x10], 0x104
      ,===< 0000:0cd5     jnz   0xcf7
      |||   0000:0cd7     cmp   word [bp-0x0e], 0x0d
     ,====< 0000:0cdb     jnz   0xcf7
     ||||   0000:0cdd     push  word [0x208]
     ||||   0000:0ce1     call  far 0x0000:0xffff
     ||||   0000:0ce6     or    ax, ax
    ,=====< 0000:0ce8     jz    0xcf7
    |||||   0000:0cea     push  word [0x208]
    |||||   0000:0cee     push  0x01
    |||||   0000:0cf0     call  far 0x0000:0xffff
   ,======< 0000:0cf5     jmp   0xd39
   |```---> 0000:0cf7     push  word [0x20a]
   |   ||   0000:0cfb     lea   ax, word [bp-0x12]
   |   ||   0000:0cfe     push  ss
   |   ||   0000:0cff     push  ax
   |   ||   0000:0d00     call  far 0x0000:0xffff
   |   ||   0000:0d05     or    ax, ax
   |  ,===< 0000:0d07     jnz   0xd39
   |  |||   0000:0d09     cmp   word [0x208], ax                       ; [0x208:2]=0x7270
   | ,====< 0000:0d0d     jz    0xd25
   | ||||   0000:0d0f     push  word [0x208]
   | ||||   0000:0d13     push  word [0x1fa]
   | ||||   0000:0d17     lea   ax, word [bp-0x12]
   | ||||   0000:0d1a     push  ss
   | ||||   0000:0d1b     push  ax
   | ||||   0000:0d1c     call  far 0x0000:0xffff
   | ||||   0000:0d21     or    ax, ax
