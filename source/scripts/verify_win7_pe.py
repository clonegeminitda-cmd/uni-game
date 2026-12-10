import struct
import sys
from pathlib import Path

# Known Windows 8+ / Windows 10+ APIs that break on vanilla Windows 7 SP1
WIN8_PLUS_APIS = {
    "WaitOnAddress",
    "WakeByAddressSingle",
    "WakeByAddressAll",
    "GetSystemTimePreciseAsFileTime",
    "PrefetchVirtualMemory",
    "SetProcessDpiAwarenessContext",
    "GetDpiForWindow",
    "DiscardVirtualMemory",
    "GetCurrentThreadStackLimits",
    "SetThreadDescription",
    "RtlGetVersion",  # OK in ntdll, flag only if unexpected
    "BCryptGenRandom",  # Note: bcrypt.dll exists on Windows 7 SP1!
}

WIN8_HARD_BREAK = {
    "WaitOnAddress",
    "WakeByAddressSingle",
    "WakeByAddressAll",
    "GetSystemTimePreciseAsFileTime",
    "SetProcessDpiAwarenessContext",
    "GetDpiForWindow",
    "SetThreadDescription",
    "ProcessPrng",
}

def rva_to_offset(rva, sections):
    for va, vsize, raw_size, raw_ptr in sections:
        size = max(vsize, raw_size)
        if va <= rva < va + size:
            return raw_ptr + (rva - va)
    return None

def read_cstr(data, offset):
    end = data.find(b"\x00", offset)
    if end == -1:
        return ""
    return data[offset:end].decode("ascii", errors="replace")

def inspect_pe(path: Path):
    data = path.read_bytes()
    if data[:2] != b"MZ":
        raise SystemExit(f"Not a PE file: {path}")
    pe_off = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe_off:pe_off+4] != b"PE\x00\x00":
        raise SystemExit(f"Invalid PE signature in {path}")

    coff_off = pe_off + 4
    machine, num_sections, _, _, _, opt_size, _ = struct.unpack_from("<HHIIIHH", data, coff_off)
    opt_off = coff_off + 20
    magic = struct.unpack_from("<H", data, opt_off)[0]
    is_pe32_plus = (magic == 0x20B)

    maj_os, min_os, _, _, maj_sub, min_sub = struct.unpack_from("<HHHHHH", data, opt_off + 40)
    subsystem = struct.unpack_from("<H", data, opt_off + 68)[0]

    dd_off = opt_off + (112 if is_pe32_plus else 96)
    import_rva, import_size = struct.unpack_from("<II", data, dd_off + 8)

    sec_off = opt_off + opt_size
    sections = []
    for i in range(num_sections):
        s_off = sec_off + i * 40
        vsize, va, raw_size, raw_ptr = struct.unpack_from("<IIII", data, s_off + 8)
        sections.append((va, vsize, raw_size, raw_ptr))

    imports = {}
    if import_rva != 0:
        off = rva_to_offset(import_rva, sections)
        while off is not None:
            orig_first, _, _, name_rva, first_thunk = struct.unpack_from("<IIIII", data, off)
            if orig_first == 0 and name_rva == 0 and first_thunk == 0:
                break
            dll_off = rva_to_offset(name_rva, sections)
            dll_name = read_cstr(data, dll_off) if dll_off else "<unknown>"
            thunk_rva = orig_first if orig_first != 0 else first_thunk
            thunk_off = rva_to_offset(thunk_rva, sections)
            funcs = []
            if thunk_off is not None:
                step = 8 if is_pe32_plus else 4
                fmt = "<Q" if is_pe32_plus else "<I"
                ord_flag = (1 << 63) if is_pe32_plus else (1 << 31)
                cur = thunk_off
                while True:
                    val = struct.unpack_from(fmt, data, cur)[0]
                    if val == 0:
                        break
                    if (val & ord_flag) != 0:
                        funcs.append(f"Ordinal#{val & 0xFFFF}")
                    else:
                        fn_off = rva_to_offset(val, sections)
                        if fn_off is not None:
                            funcs.append(read_cstr(data, fn_off + 2))
                    cur += step
            imports[dll_name] = funcs
            off += 20

    print(f"PE File: {path} ({len(data):,} bytes)")
    print(f"Arch: {'x86_64 (PE32+)' if is_pe32_plus else 'x86 (PE32)'}")
    print(f"OS Version: {maj_os}.{min_os} | Subsystem Version: {maj_sub}.{min_sub} | Subsystem: {subsystem} (2=GUI)")
    print(f"Imported DLLs ({len(imports)}):")
    hard_issues = []
    for dll, fns in sorted(imports.items()):
        print(f"  - {dll} ({len(fns)} functions)")
        if dll.lower().startswith("api-ms-win-core-synch-l1-2-0"):
            hard_issues.append(f"{dll} (Win8+ API set)")
        for fn in fns:
            if fn in WIN8_HARD_BREAK:
                hard_issues.append(f"{dll}!{fn}")

    if hard_issues:
        print("\nWIN7 COMPATIBILITY WARNING — Win8+ imports detected:")
        for issue in hard_issues:
            print(f"  [!] {issue}")
        return 1
    else:
        print("\n[OK] Zero Win8+-only imports detected. Compatible with Windows 7 SP1+!")
        return 0

if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit("Usage: verify_win7_pe.py <path-to-exe>")
    sys.exit(inspect_pe(Path(sys.argv[1])))
