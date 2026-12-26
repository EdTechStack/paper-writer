#!/usr/bin/env python3
"""Generate the tiny PDFs used by crates/pdf/tests (committed; rerun after edits):

    python3 -I crates/pdf/tests/fixtures/make.py
"""
import os

HERE = os.path.dirname(os.path.abspath(__file__))


def pdf(objects, root=1, info=None):
    """objects: list of bytes bodies for objects 1..n. Returns a PDF with a correct xref."""
    out = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
    offsets = []
    for i, body in enumerate(objects, start=1):
        offsets.append(len(out))
        out += b"%d 0 obj\n" % i + body + b"\nendobj\n"
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1)
    for off in offsets:
        out += b"%010d 00000 n \n" % off
    trailer = b"<< /Size %d /Root %d 0 R" % (len(objects) + 1, root)
    if info:
        trailer += b" /Info %d 0 R" % info
    out += b"trailer\n" + trailer + b" >>\nstartxref\n%d\n%%%%EOF\n" % xref
    return bytes(out)


def stream(data, extra=b""):
    return b"<< /Length %d%s >>\nstream\n" % (len(data), extra) + data + b"\nendstream"


def esc(s):
    return s.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)").encode("latin-1")


def text_ops(items):
    """items: (font, size, x, y, text[, rotate90])"""
    ops = []
    for it in items:
        font, size, x, y, s = it[:5]
        rot = len(it) > 5 and it[5]
        tm = b"0 1 -1 0 %g %g Tm" % (x, y) if rot else b"1 0 0 1 %g %g Tm" % (x, y)
        ops.append(b"BT /%s %g Tf %s (%s) Tj ET" % (font.encode(), size, tm, esc(s)))
    return b"\n".join(ops)


FONTS = b"<< /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> /F2 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >> >>"

XMP = b"""<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:creator><rdf:Seq><rdf:li>Dario Abernathy</rdf:li><rdf:li>Sven Ferraro</rdf:li></rdf:Seq></dc:creator>
</rdf:Description></rdf:RDF></x:xmpmeta>
<?xpacket end="w"?>"""


def text_pdf():
    p1 = text_ops([
        ("F2", 20, 72, 700, "Selecting Evidence before"),
        ("F2", 20, 72, 676, "Writing Grounded Answers"),
        ("F1", 10, 72, 640, "Dario Abernathy, Sven Ferraro"),
        ("F1", 24, 30, 200, "arXiv:9912.10000v4 [cs.CL] 12 Apr 2021", True),
        ("F2", 12, 72, 600, "1 Introduction"),
        ("F1", 10, 72, 580, "Large pre-trained language models store factual knowledge. We combine retrie-"),
        ("F1", 10, 72, 568, "val with generation; see doi: 10.5555/2020.test-1."),
    ])
    p2 = text_ops([
        ("F2", 12, 72, 720, "2 Methods"),
        ("F1", 10, 72, 700, "We explore retrieval-augmented generation with a dense retriever."),
    ])
    objs = [
        b"<< /Type /Catalog /Pages 2 0 R /Metadata 8 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font %s >> /Contents 5 0 R >>" % FONTS,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font %s >> /Contents 6 0 R >>" % FONTS,
        stream(p1),
        stream(p2),
        b"<< /Title (Microsoft Word - draft.docx) /Producer (make.py) >>",
        stream(XMP, b" /Type /Metadata /Subtype /XML"),
    ]
    return pdf(objs, info=7)


def scanned_pdf():
    # An 8x8 gray "scan" stretched over the page; no text at all.
    img = bytes((x * 32 + y * 4) % 256 for y in range(8) for x in range(8))
    objs = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /XObject << /Im0 5 0 R >> >> /Contents 4 0 R >>",
        stream(b"q 595 0 0 842 0 0 cm /Im0 Do Q"),
        stream(img, b" /Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray /BitsPerComponent 8"),
    ]
    return pdf(objs)


def rotated_pdf():
    # Landscape display of a portrait MediaBox (/Rotate 90) with a crop box offset, plus an outline.
    # Text drawn at 90 degrees in page space reads upright once the page is displayed rotated.
    content = text_ops([("F2", 14, 120, 100, "1 Overview", True), ("F1", 10, 140, 100, "Rotated page text.", True)])
    objs = [
        b"<< /Type /Catalog /Pages 2 0 R /Outlines 6 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /CropBox [50 50 562 742] /Rotate 90 /Resources << /Font %s >> /Contents 4 0 R >>" % FONTS,
        stream(content),
        b"<< /Title (1 Overview) /Parent 6 0 R /Dest [3 0 R /XYZ 100 614 0] >>",
        b"<< /Type /Outlines /First 5 0 R /Last 5 0 R /Count 1 >>",
    ]
    return pdf(objs)


def labels_pdf():
    # Four pages: roman i, ii, then decimal 4455, 4456 from /PageLabels.
    streams = [text_ops([("F1", 12, 72, 700, "Page label test %d" % n)]) for n in range(1, 5)]
    objs = [
        b"<< /Type /Catalog /Pages 2 0 R /PageLabels 11 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R 6 0 R] /Count 4 >>",
    ]
    for i in range(4):
        objs.append(
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font %s >> /Contents %d 0 R >>"
            % (FONTS, 7 + i)
        )
    for s in streams:
        objs.append(stream(s))
    objs.append(b"<< /Nums [0 << /S /r >> 2 << /S /D /St 4455 >>] >>")
    return pdf(objs)


def main():
    files = {
        "text.pdf": text_pdf(),
        "scanned.pdf": scanned_pdf(),
        "rotated.pdf": rotated_pdf(),
        "labels.pdf": labels_pdf(),
        "corrupt.pdf": b"%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 9 0 R >> garbage\n%%EOF\n",
    }
    for name, data in files.items():
        with open(os.path.join(HERE, name), "wb") as f:
            f.write(data)
        print(name, len(data))


if __name__ == "__main__":
    main()
