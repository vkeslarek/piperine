"""Writes b4v5ld.c with `(1.0 - T5)` of dVdseffCV_dVb read as `(T4 - T5)`, the form release 4.6.2 has (both places)."""
import re, sys
src, out = sys.argv[1:]
text = open(f'{src}/spicelib/devices/bsim4v5/b4v5ld.c', encoding='latin-1').read()
text, count = re.subn(r'dVdseffCV_dVb = dT0_dVb \* \(1\.0 - T5\)', 'dVdseffCV_dVb = dT0_dVb * (T4 - T5)', text)
print('replaced', count)
open(f'{out}/b4v5ld.c', 'w', encoding='latin-1').write(text)
