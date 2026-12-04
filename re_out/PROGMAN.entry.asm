            ;-- entry0:
            0000:10b9     xor   bp, bp
            0000:10bb     push  bp
            0000:10bc     call  far 0x0000:0xffff
            0000:10c1     or    ax, ax
        ,=< 0000:10c3     jz    0x1113
        |   0000:10c5     add   cx, 0x100
       ,==< 0000:10c9     jb    0x1113
       ||   0000:10cb     mov   word [0x310], cx
       ||   0000:10cf     mov   word [0x312], si
       ||   0000:10d3     mov   word [0x314], di
       ||   0000:10d7     mov   word [0x316], bx
       ||   0000:10db     mov   word [0x318], es
       ||   0000:10df     mov   word [0x31a], dx
       ||   0000:10e3     xor   ax, ax
       ||   0000:10e5     push  ax
       ||   0000:10e6     call  far 0x0000:0xffff
       ||   0000:10eb     push  word [0x314]
       ||   0000:10ef     call  far 0x0000:0xffff
       ||   0000:10f4     or    ax, ax
      ,===< 0000:10f6     jz    0x1113
      |||   0000:10f8     push  word [0x314]
      |||   0000:10fc     push  word [0x312]
      |||   0000:1100     push  word [0x318]
      |||   0000:1104     push  word [0x316]
      |||   0000:1108     push  word [0x31a]
      |||   0000:110c     call  0xe30
      |||   0000:110f     push  ax
      |||   0000:1110     call  0x10a3
      ```-> 0000:1113     mov   al, 0xff
            0000:1115     push  ax
            0000:1116     call  0x10a3
            0000:1119     push  ss
            0000:111a     add   byte [bp+di*1], al
            0000:111c     add   word [bx+0x02], sp
            0000:111f     add   ax, word [bx+si*1]
        ,=< 0000:1121     jmp   0x1123
        `-> 0000:1123     add   ax, word [bx+di*1]
            0000:1125     fadd  dword [bx+si*1]
            0000:1127     add   ax, word [bx+si*1]
            0000:1129     insb
            0000:112a     add   byte [bp+di*1], al
            0000:112c     add   word [bx+di*1], bp
            0000:112e     add   al, byte [bp+di*1]
            0000:1130     add   byte [bp], ch
            0000:1133     add   al, byte [bx+si*1]
            0000:1135     arpl  word [bx+si*1], ax
            0000:1137     add   al, byte [bx+si*1]
            0000:1139     add   byte [bx+si*1], al
            0000:113b     add   ax, word [bx+di*1]
            0000:113d     mov   si, 0x300
            0000:1140     add   byte [bx+di*1], dh
            0000:1143     add   ax, word [bx+di*1]
            0000:1145     enter 0x300, 0x00
        ,=< 0000:1149     jb    0x114b
        `-> 0000:114b     add   al, byte [bx+si*1]
            0000:114d     xor   al, byte [bx+si*1]
            0000:114f     add   ax, word [bx+si*1]
            0000:1151     add   byte [bx+si*1], al
            0000:1153     add   ax, word [bx+di*1]
            0000:1155     mov   si, 0x301
