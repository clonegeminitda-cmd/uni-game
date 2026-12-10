import struct
import sys
from pathlib import Path

def inspect_elf(path: Path):
    data = path.read_bytes()
    if data[:4] != b"\x7fELF":
        raise SystemExit(f"Not an ELF file: {path}")
    ei_class = data[4]
    ei_data = data[5]
    e_type, e_machine = struct.unpack_from("<HH", data, 16)
    e_phoff = struct.unpack_from("<Q", data, 32)[0]
    e_phentsize, e_phnum = struct.unpack_from("<HH", data, 54)

    has_interp = False
    interp_str = ""
    for i in range(e_phnum):
        p_off = e_phoff + i * e_phentsize
        p_type = struct.unpack_from("<I", data, p_off)[0]
        if p_type == 3:  # PT_INTERP
            has_interp = True
            p_offset, _, _, p_filesz = struct.unpack_from("<QQQQ", data, p_off + 8)
            interp_str = data[p_offset:p_offset+p_filesz].split(b"\x00")[0].decode("ascii", errors="replace")

    cls_name = "ELF64" if ei_class == 2 else "ELF32"
    end_name = "LSB (little-endian)" if ei_data == 1 else "MSB"
    mach_name = "x86_64" if e_machine == 62 else f"machine={e_machine}"
    link_kind = f"DYNAMIC (interp={interp_str})" if has_interp else "STATIC (zero glibc dependency!)"
    print(f"[OK] {path.name}: {cls_name} {end_name} {mach_name} | {len(data):,} bytes | {link_kind}")

if __name__ == "__main__":
    for p in sys.argv[1:]:
        inspect_elf(Path(p))
