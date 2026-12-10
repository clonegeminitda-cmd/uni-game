import ctypes
import struct
import sys
from pathlib import Path

MANIFEST_XML = b"""<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="1.0.0.0" processorArchitecture="amd64" name="Astrix.VietIME" type="win32"/>
  <description>VietIME Game-Safe Vietnamese IME</description>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
        processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{35138b9a-5d96-4fbd-8e2d-a2440225f93a}"/>
      <supportedOS Id="{4a2f28e3-53b9-4441-ba9c-d69d4a4a6e38}"/>
      <supportedOS Id="{1f676c76-80e1-4239-95bb-83d0f6d0da78}"/>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true</dpiAware>
    </windowsSettings>
  </application>
</assembly>
"""

def parse_ico_resources(ico_path: Path):
    data = ico_path.read_bytes()
    reserved, ico_type, count = struct.unpack_from("<HHH", data, 0)
    if reserved != 0 or ico_type != 1 or count == 0:
        raise ValueError(f"Invalid ICO file: {ico_path}")
    grp = bytearray(struct.pack("<HHH", 0, 1, count))
    images = []
    for i in range(count):
        b_w, b_h, b_cc, b_res, planes, bitcount, bytes_in_res, img_off = struct.unpack_from(
            "<BBBBHHII", data, 6 + i * 16
        )
        icon_id = i + 1
        img_bytes = data[img_off : img_off + bytes_in_res]
        images.append((icon_id, img_bytes))
        grp.extend(struct.pack("<BBBBHHIH", b_w, b_h, b_cc, b_res, planes or 1, bitcount or 32, bytes_in_res, icon_id))
    return bytes(grp), images

def embed_manifest(exe_path: Path, ico_path: Path | None = None):
    k32 = ctypes.windll.kernel32
    k32.BeginUpdateResourceW.argtypes = [ctypes.c_wchar_p, ctypes.c_bool]
    k32.BeginUpdateResourceW.restype = ctypes.c_void_p
    k32.UpdateResourceW.argtypes = [
        ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_uint16, ctypes.c_void_p, ctypes.c_uint32
    ]
    k32.UpdateResourceW.restype = ctypes.c_bool
    k32.EndUpdateResourceW.argtypes = [ctypes.c_void_p, ctypes.c_bool]
    k32.EndUpdateResourceW.restype = ctypes.c_bool

    h = k32.BeginUpdateResourceW(str(exe_path), False)
    if not h:
        raise SystemExit(f"BeginUpdateResourceW failed for {exe_path}")
    # RT_MANIFEST = 24, CREATEPROCESS_MANIFEST_RESOURCE_ID = 1, LANG_ENGLISH_US = 1033
    ok = k32.UpdateResourceW(h, ctypes.c_void_p(24), ctypes.c_void_p(1), 1033, MANIFEST_XML, len(MANIFEST_XML))
    if not ok:
        k32.EndUpdateResourceW(h, True)
        raise SystemExit("UpdateResourceW (manifest) failed")

    if ico_path is None:
        default_ico = Path(__file__).resolve().parent.parent / "crates" / "vietime-windows" / "assets" / "vietime.ico"
        if default_ico.exists():
            ico_path = default_ico

    if ico_path and ico_path.exists():
        grp_bytes, images = parse_ico_resources(ico_path)
        # RT_ICON = 3, RT_GROUP_ICON = 14
        for icon_id, img_bytes in images:
            if not k32.UpdateResourceW(h, ctypes.c_void_p(3), ctypes.c_void_p(icon_id), 1033, img_bytes, len(img_bytes)):
                k32.EndUpdateResourceW(h, True)
                raise SystemExit(f"UpdateResourceW (RT_ICON #{icon_id}) failed")
        if not k32.UpdateResourceW(h, ctypes.c_void_p(14), ctypes.c_void_p(1), 1033, grp_bytes, len(grp_bytes)):
            k32.EndUpdateResourceW(h, True)
            raise SystemExit("UpdateResourceW (RT_GROUP_ICON #1) failed")
        print(f"[OK] Embedded {len(images)}-size app icon ({ico_path.name}) into {exe_path}")

    if not k32.EndUpdateResourceW(h, False):
        raise SystemExit("EndUpdateResourceW failed")
    print(f"[OK] Embedded ComCtl32 v6 + Win7/10/11 + DPI manifest into {exe_path}")

if __name__ == "__main__":
    exe = Path(sys.argv[1])
    ico = Path(sys.argv[2]) if len(sys.argv) > 2 else None
    embed_manifest(exe, ico)
