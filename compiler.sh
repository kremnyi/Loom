#!/bin/bash
exec xcrun swiftc -Xlinker -rpath -Xlinker "$SWIFT_RUNTIME" "$@"
