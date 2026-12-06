#!/usr/bin/env python3
"""Package browser/Node JS + WASM release artifacts from `web/public/pkg/`.

Generates inside `--out-dir` (default: `web/dist`):
  - `menk-to-utn57-js-v<version>.zip` (standard ESM + `.wasm` + `.d.ts` + `package.json` + `LICENSE`)
  - `menk_to_utn57.standalone.js`     (single-file self-contained ESM with Base64-inlined WASM)
  - `menk_to_utn57.standalone.d.ts`   (TypeScript declarations for the standalone ESM)
  - `SHA256SUMS.txt`                  (SHA-256 checksums for all generated files)
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import pathlib
import re
import tomllib
import zipfile

EXPORTED_FUNCTIONS = (
    "infer_standard_latin",
    "minimize_unicode_fvs",
    "resolve_menk_to_unicode",
)


def build_standalone_js(js_src: str, wasm_bytes: bytes) -> str:
    b64 = base64.b64encode(wasm_bytes).decode("ascii")

    out, ts_count = re.subn(
        r'/\* @ts-self-types="\./menk_to_utn57\.d\.ts" \*/',
        '/* @ts-self-types="./menk_to_utn57.standalone.d.ts" */',
        js_src,
        count=1,
    )
    if ts_count != 1:
        raise RuntimeError("expected @ts-self-types header in menk_to_utn57.js")

    for fn_name in EXPORTED_FUNCTIONS:
        pattern = rf"(export function {re.escape(fn_name)}\([^)]*\) \{{\n)"
        replacement = (
            r"\1    if (wasm === undefined) initSync({ module: __decodeEmbeddedWasm() });\n"
        )
        out, fn_count = re.subn(pattern, replacement, out, count=1)
        if fn_count != 1:
            raise RuntimeError(f"expected `export function {fn_name}` in menk_to_utn57.js")

    out, url_count = re.subn(
        r"module_or_path = new URL\('menk_to_utn57_bg\.wasm', import\.meta\.url\);",
        "module_or_path = __decodeEmbeddedWasm();",
        out,
        count=1,
    )
    if url_count != 1:
        raise RuntimeError("expected default URL('menk_to_utn57_bg.wasm') in menk_to_utn57.js")

    helper = f"""
const __EMBEDDED_WASM_B64 = "{b64}";
let __cachedWasmBytes = null;
function __decodeEmbeddedWasm() {{
    if (__cachedWasmBytes !== null) return __cachedWasmBytes;
    if (typeof atob === "function") {{
        const bin = atob(__EMBEDDED_WASM_B64);
        const bytes = new Uint8Array(bin.length);
        for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
        __cachedWasmBytes = bytes;
        return bytes;
    }}
    __cachedWasmBytes = Uint8Array.from(Buffer.from(__EMBEDDED_WASM_B64, "base64"));
    return __cachedWasmBytes;
}}
"""
    out = out.replace(
        "export { initSync, __wbg_init as default };",
        helper.lstrip("\n") + "\nexport { initSync, __wbg_init as default };",
        1,
    )
    return out


def write_zip_entry(zf: zipfile.ZipFile, arcname: str, data: bytes) -> None:
    info = zipfile.ZipInfo(filename=arcname, date_time=(2026, 1, 1, 0, 0, 0))
    info.compress_type = zipfile.ZIP_DEFLATED
    info.external_attr = 0o644 << 16
    zf.writestr(info, data)


def main() -> None:
    repo_root = pathlib.Path(__file__).resolve().parent.parent
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--out-dir",
        type=pathlib.Path,
        default=repo_root / "web" / "dist",
        help="Output directory for packaged JS/WASM release assets",
    )
    args = parser.parse_args()

    root_cargo = tomllib.loads((repo_root / "Cargo.toml").read_text(encoding="utf-8"))
    wasm_cargo = tomllib.loads(
        (repo_root / "web" / "wasm" / "Cargo.toml").read_text(encoding="utf-8")
    )
    version = root_cargo["package"]["version"]
    wasm_version = wasm_cargo["package"]["version"]
    if version != wasm_version:
        raise RuntimeError(
            f"version mismatch: Cargo.toml={version} vs web/wasm/Cargo.toml={wasm_version}"
        )

    pkg_dir = repo_root / "web" / "public" / "pkg"
    js_path = pkg_dir / "menk_to_utn57.js"
    wasm_path = pkg_dir / "menk_to_utn57_bg.wasm"
    dts_path = pkg_dir / "menk_to_utn57.d.ts"
    wasm_dts_path = pkg_dir / "menk_to_utn57_bg.wasm.d.ts"
    for p in (js_path, wasm_path, dts_path, wasm_dts_path):
        if not p.is_file():
            raise FileNotFoundError(f"missing {p}; run ./web/build.sh first")

    out_dir: pathlib.Path = args.out_dir
    out_dir.mkdir(parents=True, exist_ok=True)
    for stale in out_dir.iterdir():
        if stale.is_file():
            stale.unlink()

    js_src = js_path.read_text(encoding="utf-8")
    wasm_bytes = wasm_path.read_bytes()
    dts_src = dts_path.read_text(encoding="utf-8")

    # 1. Standalone single-file ESM + .d.ts
    standalone_js = build_standalone_js(js_src, wasm_bytes)
    standalone_js_path = out_dir / "menk_to_utn57.standalone.js"
    standalone_dts_path = out_dir / "menk_to_utn57.standalone.d.ts"
    standalone_js_path.write_text(standalone_js, encoding="utf-8")
    standalone_dts_path.write_text(dts_src, encoding="utf-8")

    # 2. Standard ESM + WASM zip package
    package_json = (
        json.dumps(
            {
                "name": "menk-to-utn57-wasm",
                "version": version,
                "description": "Menk PUA & Unicode Mongolian UTN #57 minimal-FVS WebAssembly bindings",
                "type": "module",
                "main": "./menk_to_utn57.js",
                "types": "./menk_to_utn57.d.ts",
                "files": [
                    "menk_to_utn57.js",
                    "menk_to_utn57_bg.wasm",
                    "menk_to_utn57.d.ts",
                    "menk_to_utn57_bg.wasm.d.ts",
                    "LICENSE",
                ],
                "license": "Apache-2.0",
                "repository": {
                    "type": "git",
                    "url": "https://github.com/Satsrag/menk-to-utn57.git",
                },
            },
            indent=2,
        )
        + "\n"
    )
    zip_name = f"menk-to-utn57-js-v{version}.zip"
    zip_path = out_dir / zip_name
    prefix = "menk-to-utn57"
    with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        write_zip_entry(zf, f"{prefix}/menk_to_utn57.js", js_src.encode("utf-8"))
        write_zip_entry(zf, f"{prefix}/menk_to_utn57_bg.wasm", wasm_bytes)
        write_zip_entry(zf, f"{prefix}/menk_to_utn57.d.ts", dts_src.encode("utf-8"))
        write_zip_entry(
            zf, f"{prefix}/menk_to_utn57_bg.wasm.d.ts", wasm_dts_path.read_bytes()
        )
        write_zip_entry(zf, f"{prefix}/package.json", package_json.encode("utf-8"))
        write_zip_entry(zf, f"{prefix}/LICENSE", (repo_root / "LICENSE").read_bytes())

    # 3. SHA-256 checksums
    assets = [zip_path, standalone_js_path, standalone_dts_path]
    sums_lines = []
    for asset in assets:
        digest = hashlib.sha256(asset.read_bytes()).hexdigest()
        sums_lines.append(f"{digest}  {asset.name}\n")
    sums_path = out_dir / "SHA256SUMS.txt"
    sums_path.write_text("".join(sums_lines), encoding="utf-8")

    print(f"Packaged JS/WASM release assets (v{version}) in {out_dir}:")
    for p in [*assets, sums_path]:
        print(f"  - {p.name} ({p.stat().st_size:,} bytes)")


if __name__ == "__main__":
    main()
