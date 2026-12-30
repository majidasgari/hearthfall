#!/bin/sh
# Launches Hearthfall from the directory it was installed in.
set -eu
DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$DIR"
exec ./hearthfall "$@"
