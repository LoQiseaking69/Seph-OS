# SephOS: `tulpa` resolves to the policy shim; .RAV IDE and editors use it through TULPA_BIN.
case ":$PATH:" in *:/usr/lib/sephos/shims:*) ;; *) PATH="/usr/lib/sephos/shims:$PATH" ;; esac
export PATH
export TULPA_BIN=/usr/lib/sephos/shims/tulpa
