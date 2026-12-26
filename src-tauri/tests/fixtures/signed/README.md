# Signed test files

One-page files with throwaway keys. No key is kept, and no name of a person
is in a file (`CN=Test key`, `CN=Test time stamp`). The files that start with
`pyhanko` come from pyHanko, the files that start with `openssl` hold a CMS of
OpenSSL 3.5.5 (`openssl cms -sign`).

| File | What it holds |
| --- | --- |
| `pyhanko-rsa.pdf` | One RSA signature over the whole file |
| `pyhanko-ecdsa-cades.pdf` | ECDSA P-256, `/ETSI.CAdES.detached` |
| `pyhanko-pss.pdf` | RSA-PSS |
| `pyhanko-certified.pdf` | A certified file that allows filling forms |
| `pyhanko-then-time-stamp.pdf` | `pyhanko-rsa.pdf` with a document time stamp after it |
| `pyhanko-time-stamp-only.pdf` | A document time stamp and no signature |
| `pyhanko-encrypted-open.pdf` | Encrypted, opens with no password |
| `pyhanko-encrypted-password.pdf` | Encrypted, needs the password `secret` |
| `openssl-sha512.pdf` | RSA with SHA-512 |
| `openssl-indefinite-length.pdf` | A CMS in BER with no length at its start |
| `openssl-no-attributes.pdf` | A CMS with no signed attributes |
| `openssl-ed25519.pdf` | An algorithm that Windows does not check in a CMS |
| `openssl-with-content.pdf` | A CMS that brings its own content |
| `openssl-gap-too-wide.pdf` | A right CMS, but `/ByteRange` also leaves out the key `/Contents` |
| `openssl-starts-late.pdf` | A right CMS, but `/ByteRange` starts at byte 9 |
| `openssl-three-parts.pdf` | A right CMS, but `/ByteRange` leaves out a second part |
