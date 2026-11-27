#!/bin/bash
# One-time: self-signed code-signing certificate "Kaido Local" in the login keychain.
# A stable signature keeps macOS privacy permissions (Accessibility, Automation) across rebuilds.
# Asks for your login password (keychain import and trust). Safe to run again: does nothing when it exists.
set -euo pipefail

NAME="Kaido Local"
KEYCHAIN="$HOME/Library/Keychains/login.keychain-db"

if security find-identity -p codesigning | grep -q "$NAME"; then
  echo "\"$NAME\" already exists, nothing to do."
  exit 0
fi

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
pass=$(/usr/bin/openssl rand -hex 16)

# /usr/bin/openssl (LibreSSL) writes a .p12 that `security import` accepts; Homebrew's OpenSSL 3 needs -legacy.
/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -subj "/CN=$NAME" \
  -addext "keyUsage=critical,digitalSignature" -addext "extendedKeyUsage=critical,codeSigning" \
  -keyout "$dir/key.pem" -out "$dir/cert.pem" 2>/dev/null
/usr/bin/openssl pkcs12 -export -inkey "$dir/key.pem" -in "$dir/cert.pem" -name "$NAME" -passout "pass:$pass" -out "$dir/id.p12"

security import "$dir/id.p12" -k "$KEYCHAIN" -P "$pass" -T /usr/bin/codesign
security add-trusted-cert -p codeSign -k "$KEYCHAIN" "$dir/cert.pem"

security find-identity -v -p codesigning | grep "$NAME"
echo "Done."
