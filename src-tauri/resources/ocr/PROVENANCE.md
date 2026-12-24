# OCR resource provenance

Byte-level SHA-256 is the identity used for every vendored OCR resource.
Runtime paths are fixed in the Rust model registry. The application downloads
no model of RapidOCR. It can download the language files of Tesseract below,
only after a click in Settings > Components.

## Tesseract languages of the release `ocr-data-1`

The release is published together with version 1.2.0. All files are
byte-for-byte copies of `tesseract-ocr/tessdata_best` at the
commit `e12c65a915945e4c28e237a9b52bc4a8f39a0cec` (Apache-2.0).
`scripts/prepare-ocr-data.ps1` downloads and checks them. The five files in
`resources/tessdata` are the same bytes as in this table. The app reads the
list from `resources/ocr-languages.json`.

| File | SHA-256 | Size |
|---|---|---:|
| `eng.traineddata` | `8280aed0782fe27257a68ea10fe7ef324ca0f8d85bd2fd145d1c2b560bcb66ba` | 15,400,601 bytes |
| `slk.traineddata` | `3553e335f64408412c8741fec19e443b5fda81d88abe59aa1401cba4e8825bed` | 11,542,252 bytes |
| `ces.traineddata` | `d821773116d3c4e0360ea750066436c60ae45af02c39da3a840a543d761b3f41` | 10,918,912 bytes |
| `deu.traineddata` | `8407331d6aa0229dc927685c01a7938fc5a641d1a9524f74838cdac599f0d06e` | 8,628,461 bytes |
| `fra.traineddata` | `907743d98915c91a3906dfbf6e48b97598346698fe53aaa797e1a064ffcac913` | 3,972,885 bytes |
| `ita.traineddata` | `8df9c89176fb93f56bf4b2d4ede04c01c1f31d4b7697fbd76cc336df700f3f38` | 8,863,635 bytes |
| `pol.traineddata` | `e80cc4cefbdface06e9223f43f089556b9dcf104020fbc0a200f6863c57d4405` | 11,978,867 bytes |
| `spa.traineddata` | `e2c1ffdad8b30f26c45d4017a9183d3a7f9aa69e59918be4f88b126fac99ab2c` | 13,570,187 bytes |
| `por.traineddata` | `711de9dbb8052067bd42f16b9119967f30bada80d57e2ef24f65d09f531adb04` | 8,159,939 bytes |
| `hun.traineddata` | `08786ad5fe25d502d1cfcdf606ba215f320409a1630109582fa1a38d93b3e32d` | 12,350,405 bytes |
| `ukr.traineddata` | `1277f6e3b6f707063a92d40e7678e7f57154e8414e328e340be9ee9275eea9c8` | 10,859,081 bytes |
| `nld.traineddata` | `92e7a1ad4bf8082e268de57c7823316ec024935702c6ed2a1e473b3a071aa733` | 8,903,736 bytes |

## Tesseract Polish language data

| File | Source | SHA-256 | Size | License |
|---|---|---|---:|---|
| `resources/tessdata/pol.traineddata` | https://github.com/tesseract-ocr/tessdata_best/raw/main/pol.traineddata | `e80cc4cefbdface06e9223f43f089556b9dcf104020fbc0a200f6863c57d4405` | 11,978,867 bytes | Apache-2.0 |

The file is downloaded byte-for-byte from the official
`tesseract-ocr/tessdata_best` repository. There is no local conversion step.

## RapidOCR PP-OCRv5 models

RapidOCR's pinned model registry at commit
`66e00f4beb4be435504ab93bf1986623ce3d3fd0` records the following official
RapidAI distribution URLs and the same model hashes:
https://github.com/RapidAI/RapidOCR/blob/66e00f4beb4be435504ab93bf1986623ce3d3fd0/python/rapidocr/default_models.yaml

| File | Source | SHA-256 | Size | License |
|---|---|---|---:|---|
| `ch_PP-OCRv5_mobile_det.onnx` | https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.3.0/onnx/PP-OCRv5/det/ch_PP-OCRv5_mobile_det.onnx | `4d97c44a20d30a81aad087d6a396b08f786c4635742afc391f6621f5c6ae78ae` | 4,819,576 bytes | Apache-2.0 |
| `latin_PP-OCRv5_rec_mobile_infer.onnx` | https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.3.0/onnx/PP-OCRv5/rec/latin_PP-OCRv5_rec_mobile_infer.onnx | `b20bd37c168a570f583afbc8cd7925603890efbcdc000a59e22c269d160b5f5a` | 7,904,513 bytes | Apache-2.0 |
| `ppocrv5_latin_dict.txt` | https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.3.0/paddle/PP-OCRv5/rec/latin_PP-OCRv5_rec_mobile_infer/ppocrv5_latin_dict.txt | `3c0a8a79b612653c25f765271714f71281e4e955962c153e272b7b8c1d2b13ff` | 1,634 bytes | Apache-2.0 |
| `LICENSE-RapidOCR-APACHE-2.0.txt` | https://raw.githubusercontent.com/RapidAI/RapidOCR/66e00f4beb4be435504ab93bf1986623ce3d3fd0/LICENSE | `3e0af25fdd06aa9586ae97adb00ea927ebe5a3805ac77d2d3a81ce5f55693333` | 11,422 bytes | Apache-2.0 |

The ONNX files are RapidAI conversions of PaddleOCR PP-OCRv5 models. The
exact converter and converter version are not embedded in the files or stated
by the pinned RapidOCR registry. Fidelity is therefore unestablished,
third-party conversion, byte-hash only. No local conversion was performed.

## ONNX Runtime

ONNX Runtime is pinned to 1.22.1. The DLL and C API header are extracted
unchanged from Microsoft's official Windows x64 release archive:
https://github.com/microsoft/onnxruntime/releases/download/v1.22.1/onnxruntime-win-x64-1.22.1.zip

The archive SHA-256 is
`855276cd4be3cda14fe636c69eb038d75bf5bcd552bda1193a5d79c51f436dfe`
and its size is 73,731,806 bytes.

| File | SHA-256 | Size | License |
|---|---|---:|---|
| `onnxruntime.dll` | `7788f3f38e9a339003f7d7e1bf47f928287cf409bb5273273149e1282fbf503f` | 12,416,032 bytes | MIT |
| `include/onnxruntime_c_api.h` | `ed5c8a336708866d21e0c3f5374229e6753088046fcbf69f81394fcbfd730609` | 281,604 bytes | MIT |
| `LICENSE-ONNXRUNTIME-MIT.txt` | `c250d6278f0b47a6439fb7592b08b58a55eb9f535aa49a1db63211c3f982b674` | 1,094 bytes | MIT |

The application compiles a local C shim against the vendored header and loads
only the fixed-path, hash-verified DLL. The CPU execution provider is the sole
provider configured. No crate build script, application startup path, or
inference path accesses the network.

## RapidOCR language verification

The official PaddleOCR PP-OCRv5 multilingual documentation lists Czech,
Polish, Slovak, and German in the supported-language set for
`latin_PP-OCRv5_mobile_rec`; English is the Latin model's base language. This
covers all five required languages: English, Slovak, Czech, German, and Polish.

Source, section 5:
https://github.com/PaddlePaddle/PaddleOCR/blob/main/docs/version3.x/algorithm/PP-OCRv5/PP-OCRv5_multi_languages.en.md
