"""Entry point: ``python -u -m rove_kernel [--figure-format png|retina|svg]``."""

import sys

from rove_kernel.kernel import main

if __name__ == "__main__":
    main(sys.argv[1:])
