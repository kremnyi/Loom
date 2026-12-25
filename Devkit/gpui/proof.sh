#!/bin/bash
"$@" || exit $?
case "$1" in *loom_gpui*) xvfb-run -a bash -c 'GPUI_TEST_ISOLATED_DISPLAY=$DISPLAY "$0" --ignored --test-threads=1 chosen_icon' "$1";; esac
