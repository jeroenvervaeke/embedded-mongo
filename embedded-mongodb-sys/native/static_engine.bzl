"""The engine as a static library an embedder can link with nothing else of it showing.

A plain archive of the engine's objects would not do: MongoDB brings its own copies of
libraries an embedder likely links too (zlib, zstd, snappy, abseil, boost, fmt, ICU), its own
C++ runtime (libstdc++) where the embedder may use libc++, and template instantiations whose
COMDAT groups the final link would merge with the embedder's -- silently, across versions.

So the archive holds one relocatable object, made in two partial links:

  1. The engine's objects, through LTO, garbage-collected from the entry points. The C++
     runtime is kept out of this link: GCC's LTO plugin cannot run lto-wrapper once
     libstdc++.a joins a partial link of this size.
  2. libstdc++, libsupc++, libgcc and libgcc_eh join with a plain `ld -r`, which also applies
     the `--wrap` flags MongoDB declares, so the runtime's own throws reach the wrapper as they
     do in the shared library.

Stage 2 also dissolves every COMDAT group (--force-group-allocation) -- only there, once the
runtime's copies of the same inline entities have joined, or the two would collide as plain
definitions. Then every symbol but the entry points is made local: GNU-unique ones are rebound
global first (rebind_unique.py), since objcopy will not localize those. The final link resolves
nothing inside the object against anything outside it. What the object leaves undefined is the
C library's, and a few weak hooks (transactional memory, zstd tracing) nothing defines.

Last, its constructors and destructors get priority 101, the first one not reserved for the
implementation. A loaded library is initialized before the program that loads it, and MongoDB
depends on that: every MONGO_INITIALIZER registers from a static constructor, and the first
embedded_mongodb_initialize() freezes the set. Linked statically, the engine's constructors
would otherwise run in link order among the embedder's -- after any of the embedder's own that
initializes the engine, as the crate's cpp/bridge.cc does.
"""

load("@bazel_tools//tools/cpp:toolchain_utils.bzl", "find_cpp_toolchain", "use_cpp_toolchain")

# Link options from the command line (`--linkopt`) that shape code generation for the LTO
# stage. The rest of them -- a version script, -z defs, --strip-all, -static-libstdc++ -- are
# about a shared library and mean nothing, or something wrong, to a partial link.
_CODEGEN_LINKOPT_PREFIXES = ["-O", "-flto", "-m"]

def _static_engine_impl(ctx):
    cc_toolchain = find_cpp_toolchain(ctx)
    linking_context = cc_common.merge_cc_infos(
        cc_infos = [dep[CcInfo] for dep in ctx.attr.deps],
    ).linking_context

    inputs = []
    archives = []
    wraps = []
    for linker_input in linking_context.linker_inputs.to_list():
        for flag in linker_input.user_link_flags:
            if flag.startswith("-Wl,--wrap="):
                wraps.append(flag[len("-Wl,"):])
        for library in linker_input.libraries:
            archive = library.pic_static_library or library.static_library
            if archive:
                inputs.append(archive)
                if library.alwayslink:
                    archives += ["-Wl,--whole-archive", archive.path, "-Wl,--no-whole-archive"]
                else:
                    archives.append(archive.path)
            else:
                objects = library.pic_objects or library.objects
                inputs += objects
                archives += [o.path for o in objects]

    codegen = [
        opt
        for opt in ctx.fragments.cpp.linkopts
        if any([opt.startswith(prefix) for prefix in _CODEGEN_LINKOPT_PREFIXES])
    ]

    stage1 = ctx.actions.declare_file(ctx.label.name + ".stage1.o")
    stage1_args = ctx.actions.args()
    stage1_args.use_param_file("@%s", use_always = True)
    stage1_args.set_param_file_format("multiline")
    stage1_args.add_all([
        "-r",
        "-nostdlib",
        # lld cannot read GCC's IR, and the toolchain may default to it.
        "-fuse-ld=bfd",
        "-flinker-output=nolto-rel",
        # GCC 14 fails an assertion in add_symbol_to_partition_1 (an internal compiler error)
        # partitioning a partial link this size, even into one partition. Without partitioning
        # LTO runs in one process, which is slower but gets through.
        "-flto-partition=none",
        "-ffunction-sections",
        "-fdata-sections",
        "-Wl,--gc-sections",
    ])
    stage1_args.add_all(codegen)
    stage1_args.add_all(ctx.attr.entry_points, format_each = "-Wl,--require-defined=%s")

    # Defined by MongoDB and only referenced once stage 2 applies --wrap: a root until then.
    stage1_args.add_all(
        ["__wrap_" + wrap[len("--wrap="):] for wrap in wraps],
        format_each = "-Wl,--require-defined=%s",
    )
    stage1_args.add("-Wl,--start-group")
    stage1_args.add_all(archives)
    stage1_args.add("-Wl,--end-group")
    stage1_args.add("-o", stage1)
    ctx.actions.run(
        executable = cc_toolchain.compiler_executable,
        arguments = [stage1_args],
        inputs = depset(inputs, transitive = [cc_toolchain.all_files]),
        outputs = [stage1],
        mnemonic = "EngineLtoPartialLink",
        progress_message = "Partially linking the embedded engine through LTO %{output}",
    )

    archive = ctx.actions.declare_file(ctx.label.name)
    entry_points = ctx.actions.declare_file(ctx.label.name + ".entry_points")
    ctx.actions.write(entry_points, "\n".join(sorted(ctx.attr.entry_points)) + "\n")
    ctx.actions.run_shell(
        command = """set -euo pipefail
compiler=$1 ld=$2 objcopy=$3 ar=$4 nm=$5 stage1=$6 entry_points=$7 rebind=$8 out=$9; shift 9
runtime=$(dirname "$("$compiler" -print-file-name=libstdc++.a)")
for archive in libstdc++.a libsupc++.a libgcc.a libgcc_eh.a; do
  test -f "$runtime/$archive" || { echo "no static $archive beside $compiler" >&2; exit 1; }
done
"$ld" -r --force-group-allocation "$@" -o "$out.stage2.o" "$stage1" \
  "$runtime/libstdc++.a" "$runtime/libsupc++.a" "$runtime/libgcc.a" "$runtime/libgcc_eh.a"
python3 "$rebind" "$out.stage2.o"
"$objcopy" --strip-debug --wildcard --keep-global-symbol='embedded_mongodb_*' \
  --rename-section .init_array=.init_array.00101 --rename-section .fini_array=.fini_array.00101 \
  "$out.stage2.o" "$out.o"
global=$("$nm" -g --defined-only "$out.o" | awk '{print $3}' | sort)
if [ "$global" != "$(cat "$entry_points")" ]; then
  echo "the engine object defines these globals, not exactly the entry points:" >&2
  echo "$global" >&2
  exit 1
fi
if readelf -g "$out.o" | grep -q COMDAT; then
  echo "the engine object still carries COMDAT groups" >&2
  exit 1
fi
rm -f "$out"
"$ar" rcsD "$out" "$out.o"
rm -f "$out.o" "$out.stage2.o"
""",
        arguments = [
            cc_toolchain.compiler_executable,
            cc_toolchain.ld_executable,
            cc_toolchain.objcopy_executable,
            cc_toolchain.ar_executable,
            cc_toolchain.nm_executable,
            stage1.path,
            entry_points.path,
            ctx.file._rebind_unique.path,
            archive.path,
        ] + wraps,
        inputs = depset([stage1, entry_points, ctx.file._rebind_unique], transitive = [cc_toolchain.all_files]),
        outputs = [archive],
        mnemonic = "EngineStaticArchive",
        progress_message = "Sealing the embedded engine into %{output}",
    )
    return [DefaultInfo(files = depset([archive]))]

static_engine = rule(
    implementation = _static_engine_impl,
    attrs = {
        "deps": attr.label_list(providers = [CcInfo]),
        # The extern "C" API: the only symbols the archive leaves global, checked exactly.
        "entry_points": attr.string_list(mandatory = True),
        "_rebind_unique": attr.label(default = ":rebind_unique.py", allow_single_file = True),
    },
    fragments = ["cpp"],
    toolchains = use_cpp_toolchain(),
)
