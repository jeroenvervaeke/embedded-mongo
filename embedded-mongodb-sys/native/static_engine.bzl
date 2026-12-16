"""The engine as an archive a program links into itself, for GCC on Linux.

Two links rather than one, both relocatable. The first is GCC's: it runs the whole-program
optimization, so the archive holds machine code and not IR that only the same GCC can read.
The second is seal_static_engine.sh, which takes in the C++ runtime and hides every symbol but
the entry points.

Not a cc_binary, because MongoDB's toolchain and its libraries add -lm, -ldl and others to
every link. A relocatable link resolves those to glibc's static archives, or fails without them.
"""

load("@rules_cc//cc:find_cc_toolchain.bzl", "find_cc_toolchain", "use_cc_toolchain")
load("@rules_cc//cc/common:cc_info.bzl", "CcInfo")

def _static_engine_impl(ctx):
    compiler = find_cc_toolchain(ctx).compiler_executable
    libraries = [
        library
        for linker_input in ctx.attr.engine[CcInfo].linking_context.linker_inputs.to_list()
        for library in linker_input.libraries
    ]

    inputs = []
    link = ctx.actions.args()
    link.use_param_file("@%s", use_always = True)
    link.set_param_file_format("multiline")
    link.add_all([
        "-r",
        "-nostdlib",
        "-flto",
        "-flinker-output=nolto-rel",
        # GCC 14 crashes when it splits a relocatable link of this size into partitions.
        "-flto-partition=none",
        "-fuse-ld=bfd",
        "-Os",
        "-fPIC",
        # A relocatable link keeps every global, so dead code goes in the second link, which
        # can only drop whole sections.
        "-ffunction-sections",
        "-fdata-sections",
    ])
    for library in libraries:
        archive = library.pic_static_library or library.static_library
        if not archive:
            fail("{} has no static library".format(library))
        inputs.append(archive)
        if library.alwayslink:
            link.add_all(["-Wl,--whole-archive", archive, "-Wl,--no-whole-archive"])
        else:
            link.add(archive)

    optimized = ctx.actions.declare_file(ctx.label.name + ".o")
    link.add("-o", optimized)
    ctx.actions.run(
        executable = compiler,
        arguments = [link],
        inputs = inputs,
        outputs = [optimized],
        mnemonic = "StaticEngineLto",
        progress_message = "Optimizing the static engine",
        use_default_shell_env = True,
    )

    ctx.actions.run(
        executable = ctx.executable._seal,
        arguments = [compiler, optimized.path, ctx.file.header.path, ctx.outputs.out.path],
        inputs = [optimized, ctx.file.header],
        outputs = [ctx.outputs.out],
        mnemonic = "SealStaticEngine",
        progress_message = "Sealing the static engine",
        use_default_shell_env = True,
    )
    return [DefaultInfo(files = depset([ctx.outputs.out]))]

static_engine = rule(
    implementation = _static_engine_impl,
    attrs = {
        "engine": attr.label(mandatory = True, providers = [CcInfo]),
        "header": attr.label(mandatory = True, allow_single_file = [".h"]),
        "out": attr.output(mandatory = True),
        "_seal": attr.label(
            default = "seal_static_engine.sh",
            allow_single_file = True,
            executable = True,
            cfg = "exec",
        ),
    },
    toolchains = use_cc_toolchain(),
)
