# Pinned third-party sources for the fonts-thesis and styles-csl components.
# shellcheck shell=bash

FONTS_VERSION=1
STYLES_VERSION=1

LIBERTINUS_URL=https://github.com/alerque/libertinus/releases/download/v7.051/Libertinus-7.051.zip
LIBERTINUS_SHA256=4d9be29b5cb380c35af8ba967abcc752ad1e07be1f738a9789c33e0dd7478c92

# GUST Font License. CTAN has no versioned archive URL; the pin is of the 2026-06-22 release.
NCM_URL=https://mirrors.ctan.org/fonts/newcomputermodern.zip
NCM_SHA256=9cc2e55835ab9adac227ccf1b8ed68bc0f73845489ea3533b88a1f56bd05d79a

# GNU FreeFont (GPLv3 with font exception).
FREEFONT_URL=https://ftp.gnu.org/gnu/freefont/freefont-otf-20120503.tar.gz
FREEFONT_SHA256=3a6c51868c71b006c33c4bcde63d90927e6fcca8f51c965b8ad62d021614a860

# TinyTeX-based TeX Live 2026 (`tex` component, Issue 6 §3.1). The darwin
# archive contains universal binaries, so one build runs on both Mac targets. TeX
# Live has x64 binaries only for Windows; ARM64 PCs run them under emulation.
# `TEXLIVE_PACKAGES` is the thesis package set installed with tlmgr; keep the
# list free of `<pkg>.<arch>` dependency entries (tlmgr resolves those), and raise
# `TEX_REVISION` in make-manifest.py when it changes.
TEXLIVE_VERSION=2026
TINYTEX_RELEASE=2026.12.04
TINYTEX_BASE=https://github.com/rstudio/tinytex-releases/releases/download/v${TINYTEX_RELEASE}
TINYTEX_MAC=TinyTeX-1-darwin-v${TINYTEX_RELEASE}.tar.xz
TINYTEX_MAC_SHA256=e2e921e6f5af4a49ff326c7082f82657228dda3fe6294187ee0177b88824b268
TINYTEX_WINDOWS=TinyTeX-1-windows-v${TINYTEX_RELEASE}.exe
TINYTEX_WINDOWS_SHA256=2b2293bfbdf03557b5a680f32a6aaee7f35ec9653a776c4e215522b83155e8c0
# Linux packs are per architecture: x86_64 and aarch64 TeX Live binaries.
TINYTEX_LINUX_X86_64=TinyTeX-1-linux-x86_64-v${TINYTEX_RELEASE}.tar.xz
TINYTEX_LINUX_X86_64_SHA256=13d4d59352f1a16c93bc982ac5c6d23f4b6b8f3c9b3f6399d7a75f28c0ead03f
TINYTEX_LINUX_AARCH64=TinyTeX-1-linux-arm64-v${TINYTEX_RELEASE}.tar.xz
TINYTEX_LINUX_AARCH64_SHA256=ab5174fd70b58286c20861129026f9de0943fdc04705b6db9d18018e4e7e313a
# Same URL as `latex_host::dist::CTAN_MIRROR` (pinned, never user input).
TEX_CTAN_MIRROR=https://mirror.ctan.org/systems/texlive/tlnet
TEXLIVE_PACKAGES="amscls amsfonts amsmath atbegshi atveryend auxhook babel babel-english \
babel-german biber biblatex bibtex bigintcalc bitset bookmark booktabs caption cleveref cm \
csquotes ctablestack datatool dehyph dvipdfmx dvips ec enumitem epstopdf epstopdf-pkg etex \
etexcmds etoolbox euenc extractbb fancyvrb filehook firstaid float fontspec fp framed geometry \
gettitlestring glossaries glyphlist graphics graphics-cfg graphics-def helvetic hycolor hyperref \
hyph-utf8 hyphen-base hyphen-english ieeetran iftex inconsolata infwarerr intcalc kastrup \
knuth-lib koma-script kpathsea kvdefinekeys kvoptions kvsetkeys l3kernel l3packages latex \
latex-bin latex-fonts latex-lab latexconfig latexdiff latexmk letltxmacro libertinus libertinus-fonts \
libertinus-otf listings lm lm-math logreq ltxcmds lua-alt-getopt lua-uni-algos luahbtex \
lualatex-math lualibs luaotfload luatex luatexbase makeindex mdwtools memoir metafont mfirstuc \
mfware microtype modes mylatexformat nameref natbib newtx pdfescape pdfmanagement pdftex pdftexcmds pgf plain \
psnfss refcount rerunfilecheck siunitx stringenc substr symbol tagpdf tex tex-ini-files texcount \
texlive-scripts texlive-scripts-extra texlive.infra times tipa tools tracklang ulem unicode-data \
unicode-math uniquecounter url xcolor xetex xetexconfig xfor xkeyval xpatch xunicode zapfding zref colorprofiles"

# CSL styles (CC BY-SA 3.0) at a pinned commit of citation-style-language/styles.
CSL_COMMIT=af0aea3fffd44fe798cce9285598d0d5cf62ef23
CSL_STYLES="ieee apa chicago-author-date harvard-cite-them-right din-1505-2 modern-language-association"

# Hunspell dictionaries (`dict:<lang>` components) from wooorm/dictionaries at a
# pinned commit. en_US: SCOWL/Hunspell en_US 2020.12.07 (MIT/BSD-style, see its
# license file); de_DE: igerman98 (GPL-2.0 or GPL-3.0). Both are redistributed
# unmodified with their license files.
DICTS_VERSION=1
DICTS_COMMIT=8cfea406b505e4d7df52d5a19bce525df98c54ab
# <lang> <wooorm dir> <aff sha256> <dic sha256> <license sha256>
DICTS="en_US:en:8ae1f19d4840d957728ad90555d5a8dff6cc5c046279c95ff0c00fc0a0136c7b:f0b1a234bd178bdd01875b2a392a9647f888b8fe879f79c52aae62c2759b3647:2a7e8d8ae9e8facc84818546ae2a8d83aec5e9c80a675ff789acd1c338b53b3d
de_DE:de:57fdd1b16aac2131003c91e0cf2a488becb970382a402a9ce089307301cb3ef0:b5c781a0cf6f285fb6b9b8ab02fbea104b987104a1efdda8a835837e89e3ec77:03abf202c6e207d41f054083cafccbb174a30f6b330ea8dba3aeef0a279cb83e"
