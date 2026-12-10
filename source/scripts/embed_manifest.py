import ctypes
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

def embed_manifest(exe_path: Path):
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
    # RT_MANIFEST = 24, CREATEPROCESS_MANIFEST_RESOURCE_ID = 1, MAKELANGID(LANG_ENGLISH, SUBLANG_ENGLISH_US) = 1033
    ok = k32.UpdateResourceW(h, ctypes.c_void_p(24), ctypes.c_void_p(1), 1033, MANIFEST_XML, len(MANIFEST_XML))
    if not ok:
        k32.EndUpdateResourceW(h, True)
        raise SystemExit("UpdateResourceW failed")
    if not k32.EndUpdateResourceW(h, False):
        raise SystemExit("EndUpdateResourceW failed")
    print(f"[OK] Embedded ComCtl32 v6 + Win7/10/11 + DPI manifest into {exe_path}")

if __name__ == "__main__":
    embed_manifest(Path(sys.argv[1]))
