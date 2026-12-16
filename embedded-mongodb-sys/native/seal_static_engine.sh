#!/bin/bash
# Turns the engine's relocatable object into the archive a program links.
#
#   seal_static_engine.sh <cc> <engine-object> <header> <archive>
#
# The archive holds one object that carries its own C++ runtime and defines no global symbol
# but the entry points <header> declares. That is what a shared library gets from a version
# script, and it is what lets a program link the engine beside its own zlib, boost or libc++.
set -euo pipefail

cc=$1
object=$2
header=$3
archive=$4

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The compiler's own binutils: the ones on PATH can be older than the objects it writes.
tool() { "$cc" -print-prog-name="$1"; }
runtime() { "$cc" -print-file-name="$1"; }

grep -oE 'embedded_mongodb_[a-z_]+\(' "$header" | tr -d '(' | sort -u > "$work/entry-points"

roots=()
while read -r name; do roots+=("--undefined=$name"); done < "$work/entry-points"

# --force-group-allocation dissolves COMDAT groups. The linker keeps one copy of a group
# across the whole program, matched by name, so a group left here could be dropped in favour
# of the program's own copy and take with it symbols that are local to this object.
"$(tool ld)" -r --gc-sections --force-group-allocation \
    --entry=embedded_mongodb_initialize "${roots[@]}" --wrap=__cxa_throw \
    "$object" \
    --start-group "$(runtime libstdc++.a)" "$(runtime libgcc.a)" "$(runtime libgcc_eh.a)" --end-group \
    -o "$work/linked.o"

# objcopy does not make STB_GNU_UNIQUE symbols local, but it does make weak ones local.
"$(tool nm)" "$work/linked.o" | awk '$2 == "u" { print $3 }' > "$work/unique"
# The loader runs a shared library's constructors before the program's. In one program they
# share an .init_array, which the linker fills in an order of its own, so the engine's move to
# the first priority open to a program. cpp/bridge.cc initializes MongoDB from a constructor,
# and MongoDB aborts when its own have not all run by then.
"$(tool objcopy)" --weaken-symbols="$work/unique" \
    --rename-section .init_array=.init_array.00101 "$work/linked.o" "$work/weakened.o"
"$(tool objcopy)" --keep-global-symbols="$work/entry-points" --strip-unneeded \
    "$work/weakened.o" "$work/embedded_mongodb_native.o"

"$(tool nm)" --extern-only --defined-only "$work/embedded_mongodb_native.o" \
    | awk '{ print $3 }' | sort > "$work/exported"
diff "$work/entry-points" "$work/exported" \
    || { echo "the static engine does not define exactly the entry points in $header" >&2; exit 1; }

# A mangled name that is still undefined is C++ the link left out. The program's own link
# would report it, hours after this one could have.
"$(tool nm)" --undefined-only "$work/embedded_mongodb_native.o" | grep ' U _Z' \
    && { echo 'the static engine has undefined C++ symbols' >&2; exit 1; }

rm -f "$archive"
"$(tool ar)" rcsD "$archive" "$work/embedded_mongodb_native.o"
