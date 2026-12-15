"""Rebind every STB_GNU_UNIQUE symbol of an ELF64 relocatable object to STB_GLOBAL, in place.

objcopy will not localize a GNU-unique symbol; once global, --keep-global-symbol does."""
import struct
import sys

STB_GLOBAL, STB_GNU_UNIQUE, SHT_SYMTAB = 1, 10, 2
SHDR = struct.Struct("<IIQQQQIIQQ")

path = sys.argv[1]
with open(path, "r+b") as f:
    data = bytearray(f.read())
    assert data[:4] == b"\x7fELF" and data[4] == 2 and data[5] == 1, "want ELF64 little-endian"
    (shoff,) = struct.unpack_from("<Q", data, 0x28)
    shentsize, shnum = struct.unpack_from("<HH", data, 0x3A)
    if shnum == 0:
        # Extended numbering: past 0xff00 sections the count lives in section 0's sh_size.
        shnum = SHDR.unpack_from(data, shoff)[5]
    changed = 0
    for index in range(shnum):
        _, sh_type, _, _, offset, size, _, _, _, entsize = SHDR.unpack_from(data, shoff + index * shentsize)
        if sh_type != SHT_SYMTAB:
            continue
        for at in range(offset, offset + size, entsize):
            info = data[at + 4]
            if info >> 4 == STB_GNU_UNIQUE:
                data[at + 4] = (STB_GLOBAL << 4) | (info & 0xF)
                changed += 1
    f.seek(0)
    f.write(data)
print(f"{path}: {changed} GNU-unique symbols rebound global")
