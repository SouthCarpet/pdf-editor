# Locked test files

Each file has three pages with the words "Locked page 1" to "Locked page 3".
The passwords are `user` (to open) and `owner` (to change the limits).

- `qpdf-*`: qpdf 12.3.2, with `/Encrypt` behind a reference.
- `mupdf-*`: PyMuPDF 2.0 (MuPDF 1.28.5), with the `/Encrypt` dictionary in the
  trailer itself. `mupdf-xref-stream-*` has it in an xref stream.
- `*-open.pdf` needs the password `user`; `mupdf-slovak-password-open.pdf`
  needs `žľť-heslo`.
- `*-limits.pdf` opens with no password and limits changes.
