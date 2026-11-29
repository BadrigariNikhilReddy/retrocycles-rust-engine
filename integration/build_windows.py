"""Build the pinned Windows Retrocycles client with the original game DLLs."""

import argparse
import os
from pathlib import Path
import re
import shutil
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


def validate_import_library(mingw, archive, library):
    """Verify that the generated import library contains required symbols."""
    required = REQUIRED_SYMBOLS.get(library, [])
    if not required:
        return
    objdump = run(mingw / "objdump.exe", "-t", archive, stdout=subprocess.PIPE, text=True)
    missing = []
    for sym in required:
        if sym not in objdump.stdout:
            missing.append(sym)
    if missing:
        raise ValueError(f"Import library {archive.name} missing required symbols for {library}: {missing}")


def import_library(mingw, runtime, build, library):
    dll = runtime / (library + ".dll")
    archive = build / f"lib{library}.dll.a"
    if archive.exists() and archive.stat().st_mtime_ns >= dll.stat().st_mtime_ns:
        # Try to validate cached archive, if it fails force regeneration
        try:
            validate_import_library(mingw, archive, library)
            return archive
        except ValueError:
            # Cached archive is invalid, force regeneration
            archive.unlink()
    objdump = run(mingw / "objdump.exe", "-p", dll, stdout=subprocess.PIPE, text=True)
    print(f"  objdump -p raw output for {library}:")
    for line in objdump.stdout.splitlines():
        print(f"  | {line}")
    # Binutils versions format PE export-table rows differently.  Older
    # objdump releases print only ``[ordinal] name`` while current releases
    # may add address/ordinal columns before the final symbol name.
    # Try multiple regex patterns to capture all export formats, in order of specificity.

    # 1. Ordinal/Name Pointer Table format: [   0] SDL_AddTimer
    exports = re.findall(
        r"^\s*\[\s*\d+\]\s+([A-Za-z_][A-Za-z0-9_@$?]*)\s*$",
        objdump.stdout,
        re.MULTILINE,
    )
    if not exports:
        # 2. Export Address Table with +base format: [  1] +base[  17]  0011 SDL_ClearError
        exports = re.findall(
            r"^\s*\[\s*\d+\]\s+\S+\s+\S+\s+([A-Za-z_][A-Za-z0-9_@$?]*)\s*$",
            objdump.stdout,
            re.MULTILINE,
        )
    if not exports:
        # Try alternative objdump format: address ordinal name
        exports = re.findall(
            r"^\s*[0-9a-fA-F]+\s+\d+\s+\d+\s+([A-Za-z_][A-Za-z0-9_@$?]*)\s*$",
            objdump.stdout,
            re.MULTILINE,
        )
    if not exports:
        # Try another format: just the symbol name at end of line
        exports = re.findall(
            r"^\s*\S+\s+\S+\s+\S+\s+([A-Za-z_][A-Za-z0-9_@$?]*)\s*$",
            objdump.stdout,
            re.MULTILINE,
        )
    # Fallback: extract all C-like identifiers from export table lines
    # This handles formats like: [  1] +base[  17]  0011 SDL_ClearError
    if not exports:
        exports = re.findall(
            r"^\s*\[\s*\d+\].*?\b([A-Za-z_][A-Za-z0-9_@$?]*)\b",
            objdump.stdout,
            re.MULTILINE,
        )
    # Even more fallback: match any line containing SDL_ or IMG_ or Mix_
    if not exports:
        exports = re.findall(
            r"\b(SDL_[A-Za-z0-9_]+|IMG_[A-Za-z0-9_]+|Mix_[A-Za-z0-9_]+)\b",
            objdump.stdout,
        )
    if not exports:
        preview = "\n".join(objdump.stdout.splitlines()[-80:])
        raise ValueError(f"No symbols in {dll}; objdump tail:\n{preview}")
    # Deduplicate while preserving order
    seen = set()
    unique_exports = []
    for sym in exports:
        if sym not in seen:
            seen.add(sym)
            unique_exports.append(sym)
    definition = build / f"{library}.def"
    write_if_changed(definition, "EXPORTS\n" + "\n".join(unique_exports) + "\n")
    run(mingw / "dlltool.exe", "-d", definition, "-D", dll.name, "-l", archive, cwd=build)
    validate_import_library(mingw, archive, library)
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

