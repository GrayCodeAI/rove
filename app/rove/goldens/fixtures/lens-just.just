# Replays a recorded `just rove-install` (a cargo build with a future-incompatibility warning, then
# bundle, sign and install) for the lens-just golden.
install:
    @cat ../../../rove-lens/tests/fixtures/rust/just_install.txt
