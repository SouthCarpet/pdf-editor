"""Prints what pyHanko says about each signature of a PDF, one line each.

Used by the test pades_openssl_and_pyhanko_accept_the_file. The certificate of
the last signature is the trust root, because a test certificate signs itself.
"""
import sys
import warnings

warnings.simplefilter("ignore")

from pyhanko.pdf_utils.reader import PdfFileReader
from pyhanko.sign.validation import validate_pdf_signature
from pyhanko.sign.validation.settings import KeyUsageConstraints
from pyhanko_certvalidator import ValidationContext

with open(sys.argv[1], "rb") as file:
    for signature in PdfFileReader(file).embedded_signatures:
        context = ValidationContext(
            trust_roots=[signature.signer_cert], allow_fetching=False
        )
        status = validate_pdf_signature(
            signature, context, key_usage_settings=KeyUsageConstraints(key_usage=set())
        )
        attributes = signature.signer_info["signed_attrs"]
        print(
            f"intact={status.intact}",
            f"valid={status.valid}",
            f"coverage={status.coverage.name}",
            f"changes={status.modification_level.name}",
            signature.sig_object["/SubFilter"],
            ",".join(sorted(item["type"].native for item in attributes)),
        )
