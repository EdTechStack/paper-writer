---
title: "LaTeX basics"
description: "Compile LaTeX in Paper Writer, understand the engines and write the markup you need."
readingTime: 4
---

# LaTeX basics

Paper Writer treats LaTeX as a first-class engine. It can create a new LaTeX project, adopt an
existing folder, or import from Overleaf. Compiling happens in the background; the preview updates
while you type.

## The TeX installation

LaTeX needs a TeX distribution. You have two choices in **Settings › All projects › LaTeX**:

- **Managed TeX Live** — install the app's signed component. Missing packages are installed on
  demand (leave **Install missing packages automatically** on). This is the easiest option.
- **Your own installation** — MacTeX or another TeX Live. Pick it under **Use my own TeX
  installation**.

LaTeX is optional. Typst projects do not need TeX at all.

## Compilers

A project stores its compiler in `thesis.toml` and Document Settings shows it:

- **pdfLaTeX** — the default for imported projects.
- **XeLaTeX** — often used with `fontspec`.
- **LuaLaTeX** — the default for the app's LaTeX templates.

The app reads a `% !TEX program = ...` magic comment and `fontspec` to suggest the right one. You can
change it in the Set up sheet or Document Settings.

## A project

```text
main.tex
chapters/01-introduction.tex
refs.bib
figures/
```

`main.tex` has the document class, packages, `\begin{document}` and the `\include` or `\input`
lines. The sidebar outline follows those includes.

## Common markup

```latex
\section{Introduction}
\subsection{Background}

\textbf{Bold}  \emph{Italic}  \texttt{inline code}

\begin{itemize}
  \item First item
  \item Second item
\end{itemize}

\begin{enumerate}
  \item First item
\end{enumerate}
```

## Citations and the bibliography

```latex
Retrieval-augmented generation combines a retriever with a generator~\cite{levi2024adaptive}.
```

The project's `.bib` file is the bibliography. The Set up sheet detects whether the project uses
BibTeX or Biber (BibLaTeX); citations are refreshed on each build.

## Figures, tables and math

```latex
\begin{figure}[ht]
  \centering
  \includegraphics[width=0.8\textwidth]{figures/architecture.png}
  \caption{Overview of the pipeline.}
  \label{fig:architecture}
\end{figure}

See Figure~\ref{fig:architecture}.

\begin{table}[ht]
  \centering
  \begin{tabular}{ll}
    Setting & Value \\
    Retriever & Dense \\
  \end{tabular}
  \caption{Retrieval settings.}
\end{table}

Inline math $a^2 + b^2 = c^2$.

\[
  \sum_{i=1}^{n} i = \frac{n(n+1)}{2}
\]
```

## Footnotes and page breaks

```latex
A footnote\footnote{Checked against the 2024 edition.}

\newpage
```

## Importing instead of retyping

- **File › Import from Overleaf…** takes an Overleaf source `.zip` or a git URL.
- **File › Open…** on a folder with a `.tex` main file adopts it and asks for the main file,
  compiler and bibliography tool.
- Existing `\include` chapters and `.bib` entries are detected, so the outline and library start
  populated.

See [Importing from Zotero](zotero.md) for papers and BibTeX, and
[Overleaf import and export](overleaf.md) for zip, git and folder imports.

## Where to learn more

The full reference is at [latex-project.org](https://www.latex-project.org/help/documentation/). The
app's **Help › LaTeX Basics** sheet has the same quick reference.
