//go:build !unix

package rove

import "os"

// raise ends the process as an unhandled signal would.
func raise(os.Signal) { os.Exit(2) }
