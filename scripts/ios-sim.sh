#!/bin/sh
# Prints the name of the iPhone simulator the tests run on. «iPhone 17» first: the phone
# snapshots are recorded on it, and the first simulator in the list may be one a newer Xcode
# cannot prepare (an «iPhone Duo» of iOS 27.2 failed with «Invalid connectionUUID»). Otherwise
# the first available iPhone, and «iPhone 17» when there is none: the names of simulators change
# with Xcode releases, so the Makefile asks instead of naming one.
names="$(xcrun simctl list devices available 2> /dev/null |
  sed -nE 's/^ +(iPhone[^(]*[^ (]) \(.*/\1/p')"
if printf '%s\n' "$names" | grep -qx 'iPhone 17'; then
  echo "iPhone 17"
  exit 0
fi
name="$(printf '%s\n' "$names" | head -n 1)"
echo "${name:-iPhone 17}"
