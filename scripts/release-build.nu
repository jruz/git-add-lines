use log.nu

def main [os: string, arch: string]: nothing -> nothing {
    let target = $"($arch)-($os)"
    try {
        let name = open Cargo.toml | get package.name

        log info $"building ($name) for ($target)"

        (^podman run
            --rm
            --volume $"(pwd):/workspace"
            --workdir /workspace
            --env REVISION
            --env CARGO_TARGET_DIR=target/zigbuild
            ghcr.io/rust-cross/cargo-zigbuild:0.23.4
            bash -c $"rustup target add ($target) && cargo zigbuild --release --target ($target)")

        cp $"target/zigbuild/($target)/release/($name)" $"($name)-($os)-($arch)"

        log ok $"($name)-($os)-($arch)"
    } catch {|err|
        log err $err.msg
        exit 1
    }
}
