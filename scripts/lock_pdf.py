"""テスト用の、パスワード付き PDF を作る(標準ライブラリだけで書く)。

使い方: py -3 -I scripts/lock_pdf.py 出力.pdf パスワード
1ページに四角と英字の1行を描き、RC4 128bit(暗号化の版3)で暗号化する。
"""

import hashlib
import sys

PAD = bytes.fromhex(
    "28BF4E5E4E758A4164004E56FFFA01082E2E00B6D0683E802F0CA9FE6453697A"
)
FILE_ID = bytes.fromhex("6F66666963652D7065656B2D74657374")  # 固定にして、毎回同じファイルになるようにする
PERMISSIONS = -4  # 印刷などをすべて許す


def rc4(key: bytes, data: bytes) -> bytes:
    s = list(range(256))
    j = 0
    for i in range(256):
        j = (j + s[i] + key[i % len(key)]) % 256
        s[i], s[j] = s[j], s[i]
    out = bytearray()
    i = j = 0
    for byte in data:
        i = (i + 1) % 256
        j = (j + s[i]) % 256
        s[i], s[j] = s[j], s[i]
        out.append(byte ^ s[(s[i] + s[j]) % 256])
    return bytes(out)


def padded(password: str) -> bytes:
    return (password.encode("latin-1") + PAD)[:32]


def owner_entry(owner: str, user: str) -> bytes:
    digest = hashlib.md5(padded(owner)).digest()
    for _ in range(50):
        digest = hashlib.md5(digest).digest()
    value = rc4(digest, padded(user))
    for round_ in range(1, 20):
        value = rc4(bytes(b ^ round_ for b in digest), value)
    return value


def file_key(user: str, o: bytes) -> bytes:
    data = padded(user) + o + PERMISSIONS.to_bytes(4, "little", signed=True) + FILE_ID
    digest = hashlib.md5(data).digest()
    for _ in range(50):
        digest = hashlib.md5(digest).digest()
    return digest


def user_entry(key: bytes) -> bytes:
    value = rc4(key, hashlib.md5(PAD + FILE_ID).digest())
    for round_ in range(1, 20):
        value = rc4(bytes(b ^ round_ for b in key), value)
    return value + bytes(16)


def object_key(key: bytes, number: int) -> bytes:
    salt = number.to_bytes(3, "little") + (0).to_bytes(2, "little")
    return hashlib.md5(key + salt).digest()[: min(len(key) + 5, 16)]


def main() -> None:
    out, password = sys.argv[1], sys.argv[2]
    o = owner_entry(password + "-owner", password)
    key = file_key(password, o)
    u = user_entry(key)

    content = (
        b"0.11 0.43 0.33 rg 72 600 300 120 re f\n"
        b"BT /F1 28 Tf 72 520 Td (Locked PDF for Office Peek) Tj ET\n"
    )
    objects = {
        1: b"<< /Type /Catalog /Pages 2 0 R >>",
        2: b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        3: b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] "
        b"/Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>",
        4: None,  # 中身(暗号化する)
        5: b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        6: b"<< /Filter /Standard /V 2 /R 3 /Length 128 /P %d /O <%s> /U <%s> >>"
        % (PERMISSIONS, o.hex().encode(), u.hex().encode()),
    }
    sealed = rc4(object_key(key, 4), content)
    objects[4] = b"<< /Length %d >>\nstream\n" % len(sealed) + sealed + b"\nendstream"

    body = bytearray(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")
    offsets = {}
    for number in sorted(objects):
        offsets[number] = len(body)
        body += b"%d 0 obj\n" % number + objects[number] + b"\nendobj\n"
    xref = len(body)
    body += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1)
    for number in sorted(objects):
        body += b"%010d 00000 n \n" % offsets[number]
    body += (
        b"trailer\n<< /Size %d /Root 1 0 R /Encrypt 6 0 R /ID [<%s> <%s>] >>\n"
        % (len(objects) + 1, FILE_ID.hex().encode(), FILE_ID.hex().encode())
    )
    body += b"startxref\n%d\n%%%%EOF\n" % xref
    with open(out, "wb") as f:
        f.write(body)


if __name__ == "__main__":
    main()
