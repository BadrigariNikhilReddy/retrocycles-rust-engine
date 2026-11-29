"""Build the pinned Windows Retrocycles client with the original game DLLs."""

import argparse
import os
from pathlib import Path
import shutil
import struct
import subprocess
import xml.etree.ElementTree as ET


def run(*args, **kwargs):
    print(f"Running: {' '.join(str(arg) for arg in args)}")
    result = subprocess.run([str(arg) for arg in args], **kwargs)
    if hasattr(result, 'stdout') and result.stdout:
        print(f"  stdout: {result.stdout}")
    if hasattr(result, 'stderr') and result.stderr:
        print(f"  stderr: {result.stderr}")
    if result.returncode != 0:
        print(f"  returncode: {result.returncode}")
        raise subprocess.CalledProcessError(result.returncode, args, result.stdout, result.stderr)
    return result


def write_if_changed(path, content):
    data = content.encode("ascii") if isinstance(content, str) else content
    if not path.exists() or path.read_bytes() != data:
        path.write_bytes(data)


def quote_ninja_path(path):
    return Path(path).as_posix().replace("$", "$$").replace(" ", "$ ").replace(":", "$:")


def quote_arg(arg):
    return subprocess.list2cmdline([str(arg).replace("\\", "/")]).replace("$", "$$")


def rebrand_header(origin, target, substitutions):
    content = origin.read_text(encoding="ascii")
    for old, new in substitutions.items():
        if old not in content:
            raise ValueError(f"Expected {old!r} in {origin}")
        content = content.replace(old, new)
    write_if_changed(target, content)


REQUIRED_SYMBOLS = {
    "SDL": ["SDL_Init", "SDL_Quit", "SDL_PollEvent", "SDL_GetError", "SDL_CreateRGBSurface", "SDL_GetAppState", "SDL_ListModes", "SDL_GetKeyName", "SDL_PumpEvents", "SDL_strlcpy", "SDL_strlcat", "SDL_SetModuleHandle", "SDL_getenv", "SDL_Quit"],
    "SDL_image": ["IMG_Load", "IMG_InvertAlpha"],
    "SDL_mixer": ["Mix_PlayingMusic", "Mix_FadeOutMusic"],
}


def validate_import_library(mingw, archive, exports):
    """Check that the i386 archive exposes exactly the DLL's named imports."""
    result = subprocess.run(
        [mingw / "nm.exe", "-g", "--defined-only", archive],
        check=True, capture_output=True, text=True,
    )
    symbols = {line.split()[-1][7:] for line in result.stdout.splitlines()
               if len(line.split()) == 3 and line.split()[-1].startswith("__imp__")}
    expected = set(exports)
    if symbols != expected:
        raise ValueError(f"{archive.name} export mismatch: "
                         f"missing {sorted(expected - symbols)}, extra {sorted(symbols - expected)}")


def pe_exports(path):
    """Return the named exports from a PE32/PE32+ DLL."""
    data = path.read_bytes()
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe:pe + 4] != b"PE\0\0":
        raise ValueError(f"Not a PE image: {path}")
    section_count = struct.unpack_from("<H", data, pe + 6)[0]
    optional_size = struct.unpack_from("<H", data, pe + 20)[0]
    optional = pe + 24
    magic = struct.unpack_from("<H", data, optional)[0]
    directory_offset = {0x10B: 96, 0x20B: 112}.get(magic)
    if directory_offset is None:
        raise ValueError(f"Unsupported PE optional header in {path}: {magic:#x}")
    export_rva = struct.unpack_from("<I", data, optional + directory_offset)[0]
    sections = []
    section_table = optional + optional_size
    for index in range(section_count):
        entry = section_table + index * 40
        virtual_size, virtual_address, raw_size, raw_offset = struct.unpack_from(
            "<IIII", data, entry + 8
        )
        sections.append((virtual_address, max(virtual_size, raw_size), raw_offset))

    def rva_offset(rva):
        for virtual_address, size, raw_offset in sections:
            if virtual_address <= rva < virtual_address + size:
                return raw_offset + rva - virtual_address
        raise ValueError(f"RVA {rva:#x} is outside all sections in {path}")

    export_offset = rva_offset(export_rva)
    number_of_names = struct.unpack_from("<I", data, export_offset + 24)[0]
    address_of_names = struct.unpack_from("<I", data, export_offset + 32)[0]
    names_offset = rva_offset(address_of_names)
    exports = []
    for index in range(number_of_names):
        name_rva = struct.unpack_from("<I", data, names_offset + index * 4)[0]
        name_offset = rva_offset(name_rva)
        end = data.index(b"\0", name_offset)
        exports.append(data[name_offset:end].decode("ascii"))
    return exports


def import_library(mingw, runtime, build, library):
    dll = runtime / (library + ".dll")
    archive = build / f"lib{library}.dll.a"
    definition = build / f"{library}.def"
    exports = pe_exports(dll)
    missing = sorted(set(REQUIRED_SYMBOLS[library]) - set(exports))
    if missing:
        raise ValueError(f"{dll.name} missing required exports: {missing}")
    content = ("EXPORTS\n" + "\n".join(exports) + "\n").encode("ascii")
    if (archive.exists() and definition.exists() and definition.read_bytes() == content
            and archive.stat().st_mtime_ns >= dll.stat().st_mtime_ns):
        try:
            validate_import_library(mingw, archive, exports)
            return archive
        except ValueError:
            pass
    write_if_changed(definition, content)
    run(mingw / "dlltool.exe", "-m", "i386", "-d", definition, "-D", dll.name, "-l", archive, cwd=build)
    validate_import_library(mingw, archive, exports)
    return archive


def build_project(args):
    source = args.source.resolve()
    build = args.build.resolve()
    toolchain = args.mingw.resolve()
    codeblocks = args.codeblocks.resolve()
    winlibs = args.winlibs.resolve()
    runtime = args.runtime.resolve()
    build.mkdir(parents=True, exist_ok=True)
    generated = build / "generated"
    generated.mkdir(exist_ok=True)
    (build / "obj").mkdir(exist_ok=True)
    resources = build / "resources"
    resources.mkdir(exist_ok=True)
    resource_files = ["armagetron.rc", "resource.h", "app.manifest", "mainicon.ico"]
    for resource_file in resource_files:
        write_if_changed(resources / resource_file, (codeblocks / resource_file).read_bytes())
    rebrand_header(source / "src/config_ide.h", generated / "config_ide.h", {
        '#define VERSION "CVS"': '#define VERSION "0.2.9.3.1"',
    })
    rebrand_header(source / "src/win32/config_common.h", generated / "config_common.h", {
        "}/Armagetron": "}/Retrocycles",
    })
    write_if_changed(generated / "config.h", '#pragma once\n#include "config_common.h"\n')
    project = ET.parse(codeblocks / "Armagetron.cbp").getroot().find("Project")
    targets = {
        "armagetronad": source,
        "winlibs": winlibs,
    }

    def locate(value):
        path = Path(value.replace("\\", "/"))
        if path.parts[0] == "..":
            return targets[path.parts[1]].joinpath(*path.parts[2:])
        return codeblocks / path

    include_paths = [generated]
    for entry in project.findall("Compiler/Add"):
        if directory := entry.get("directory"):
            path = locate(directory)
            if path.is_dir():
                include_paths.append(path)
    flags = ["-O2", "-DNDEBUG", "-DDIRTY"] + [
        entry.get("option") for entry in project.findall("Compiler/Add") if entry.get("option")
    ]
    flags.extend(["-DPROGNAME=\"Retrocycles\"", "-DPROGNAMEBASE=\"retrocycles\"", "-DPROGTITLE=\"Retrocycles\""])
    flags.extend(f"-I{path.as_posix()}" for path in include_paths)
    bridge_flags = [*args.cxx_flag, *(f"-D{define}" for define in args.define)]
    bridge_flags.extend(f"-I{path.resolve().as_posix()}" for path in args.include)
    libs = [import_library(toolchain, runtime, build, item) for item in ["SDL", "SDL_image", "SDL_mixer"]]
    libs.extend([
        winlibs / "SDL_image/VisualC/graphics/lib/libpng13.lib",
        winlibs / "libxml2/lib/libxml2.lib",
        *(lib.resolve() for lib in args.link),
    ])
    linker_args = ["-mwindows", "-static-libgcc", "-static-libstdc++"]
    generated_ninja = [
        "ninja_required_version = 1.3",
        f"cc = {quote_arg(toolchain / 'gcc.exe')}",
        f"cxx = {quote_arg(toolchain / 'g++.exe')}",
        f"rc = {quote_arg(toolchain / 'windres.exe')}",
        f"flags = {' '.join(map(quote_arg, flags))}",
        f"bridge_flags = {' '.join(map(quote_arg, bridge_flags))}",
        "rule compile_c",
        "  command = $cc $flags -MMD -MF $out.d -c $in -o $out",
        "  description = CC $out",
        "  depfile = $out.d",
        "  deps = gcc",
        "rule compile_cpp",
        "  command = $cxx $flags $unit_flags -MMD -MF $out.d -c $in -o $out",
        "  description = CXX $out",
        "  depfile = $out.d",
        "  deps = gcc",
        "rule compile_bridge_cpp",
        "  command = $cxx $flags $bridge_flags -MMD -MF $out.d -c $in -o $out",
        "  description = CXX $out",
        "  depfile = $out.d",
        "  deps = gcc",
        "rule resource",
        "  command = $rc -I resources -i $in -o $out",
        "  description = WINDRES $out",
        "rule link",
        f"  command = $cxx {' '.join(linker_args)} -o $out @$out.rsp",
        "  description = LINK $out",
        "  rspfile = $out.rsp",
        "  rspfile_content = $in -lopengl32 -lglu32 -lshell32 -lwsock32 -lgdi32 "
        + " ".join(map(quote_arg, args.link_flag)),
    ]
    objects = []
    for unit in project.findall("Unit"):
        file = unit.get("filename")
        suffix = Path(file).suffix.lower()
        if suffix not in [".c", ".cpp", ".rc"]:
            continue
        unit_path = locate(file)
        rule = {".c": "compile_c", ".cpp": "compile_cpp", ".rc": "resource"}[suffix]
        srcpath = unit_path.relative_to(source).as_posix() if unit_path.is_relative_to(source) else None
        bridged = srcpath in args.overlay
        if bridged:
            rule = "compile_bridge_cpp"
            if args.overlay_source:
                unit_path = args.overlay_source.resolve() / srcpath
        obj = f"obj/{unit_path.stem}{'_bridge' if bridged else ''}.o"
        if obj in objects:
            raise ValueError(f"Duplicate object path for {file}")
        if suffix == ".rc":
            resource_deps = " ".join(f"resources/{name}" for name in resource_files[1:])
            generated_ninja.append(f"build {obj}: {rule} resources/{unit_path.name} | {resource_deps}")
        else:
            generated_ninja.append(f"build {obj}: {rule} {quote_ninja_path(unit_path)}")
        objects.append(obj)

    for unit_path in args.compile:
        obj = f"obj/{unit_path.stem}.o"
        if obj in objects:
            raise ValueError(f"Duplicate object path for {unit_path}")
        generated_ninja.append(f"build {obj}: compile_bridge_cpp {quote_ninja_path(unit_path.resolve())}")
        objects.append(obj)

    # The pinned Code::Blocks project predates this mandatory original unit.
    particles = source / "src/tron/gParticles.cpp"
    particle_headers = source / "src/thirdparty/particles"
    generated_ninja.extend([
        f"build obj/gParticles.o: compile_cpp {quote_ninja_path(particles)}",
        f"  unit_flags = {quote_arg(f'-I{particle_headers.as_posix()}')}",
    ])
    objects.append("obj/gParticles.o")

    output = args.output
    inputs = " ".join(objects + [quote_ninja_path(lib) for lib in libs])
    generated_ninja.extend([f"build {output}: link {inputs}", f"default {output}"])
    write_if_changed(build / "build.ninja", "\n".join(generated_ninja) + "\n")
    # Print the ninja file for debugging
    print("=== BUILD.NINJA ===")
    with open(build / "build.ninja", "r") as f:
        print(f.read())
    print("=== END BUILD.NINJA ===")
    run(args.ninja, "-j", args.jobs, cwd=build)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ["source", "build", "codeblocks", "winlibs", "runtime"]:
        parser.add_argument(f"--{option}", required=True, type=Path)
    parser.add_argument("--mingw", type=Path, default=Path("C:/MinGW/bin"))
    parser.add_argument("--ninja", default=shutil.which("ninja"))
    parser.add_argument("--jobs", type=int, default=min(os.cpu_count() or 1, 6))
    parser.add_argument("--define", action="append", default=[])
    parser.add_argument("--cxx-flag", action="append", default=[])
    parser.add_argument("--link-flag", action="append", default=[])
    parser.add_argument("--overlay", action="append", default=[])
    parser.add_argument("--overlay-source", type=Path)
    parser.add_argument("--output", default="Retrocycles.exe")
    for option in ["include", "compile", "link"]:
        parser.add_argument(f"--{option}", action="append", type=Path, default=[])
    build_project(parser.parse_args())


if __name__ == "__main__":
    main()

