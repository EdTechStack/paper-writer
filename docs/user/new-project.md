---
title: "Creating a project"
description: "Set up a new thesis, paper or report in seven calm steps beside a page that shows your choices."
readingTime: 4
---

# Creating a project

Choose **New Project** on the projects home, in the project switcher, from the menu (**⌘⇧N**, **Ctrl+Shift+N** on Windows and Linux) or on a template card in **Templates**. The project is set up in seven steps. On the left is one question; on the right a sample page changes with your answers.

Your profile answers most questions for you: the kind of project, your language, your field and your university template. **Settings › New projects** holds the starting answers for the folder, writing engine, citation style and backup. Until you choose an engine there, it follows your last project or your onboarding choice. The answers are suggested; change any of them.

Use **Back** to change an earlier answer.

## The steps

1. **What are you writing?** Pick a master's thesis, bachelor's thesis, PhD thesis, paper, seminar report or exposé. Each card shows the usual length and what it contains. **Import existing project…** stays here; a LaTeX folder that still needs setup opens its own sheet.
2. **What is it about?** Type the working title; it appears on the page as you type. Pick the main language (English or German) and, for the Münster template, whether you also want a German abstract. A due date and a page limit are optional. Only the title is needed to create the project.
3. **How do you want to write?** Choose **Typst** or **LaTeX**. The same sentence is shown as source in both, and both give the page beside it. This cannot be changed later.
4. **Which template?** Click a picture to see the whole template with sample text: scroll through its pages, use the arrows in the page bar, and zoom with **+**, **−**, a pinch or by typing a percentage. You can change it later in Document Settings.
5. **Which font, which parts?** Pick one of the template's usual fonts, another font on your computer, or a font file (`.ttf`, `.otf` or `.ttc`). Pick a quick size or type any size the template allows. Switch parts such as abstract, list of figures or declaration on or off. The document beside the question follows: a new font shows at the place you are looking at, a part you switch on comes into view. With Typst this is immediate; LaTeX needs a few seconds. A font that is not shipped with the template is copied into the project, so exports and co-authors see the same document.
6. **How do you cite?** Pick the style your guideline asks for by its example. Nothing is written into the project here; the choice is used when the project is created. If the template sets its own style (for example ACL or IEEE), this step is left out.
7. **Where is it kept?** Your project is a normal folder. Choose where it goes and whether to back it up to GitHub. What is private, what is backed up and that history is always on are explained on one line each. If LaTeX or a template is still downloading, this step shows the progress; you can create the project now and start writing.

## Keys

- **↩** continues to the next step.
- **⌘↩** (**Ctrl+Enter** on Windows and Linux) creates the project from any step once there is a title. Without a title the button is pale, and clicking it or pressing the keys moves you to the title field.
- **Esc** closes New Project and returns where you came from. **Back** goes one step back.

Every step works with the keyboard alone. Focus moves to the first field of each question, and a screen reader hears the question.

## Changing an earlier answer

Changing an earlier answer keeps the later answers that still fit. If one no longer fits — the university template has no paper version, the font is not allowed by a fixed-font template, or Harvard is not available in LaTeX — the default is used instead.

Closing New Project keeps your answers until you quit the app, so you can continue where you left off. There is no discard question.

## Saving and backing up

With **Back up to GitHub** on and GitHub connected, a private copy is made at `github.com/<you>/<project-name>` right after the project opens. You do not wait for it. You can switch backups on or off later in **Settings**. If you are offline, backup waits until you are online.

LaTeX and template downloads run in the background and never block creating the project. If a download fails, the step it belongs to says why, and **Try Again** starts it again. Every change is kept in history from the first letter; see [GitHub backup explained](github-backup.md).

## Your own style file

The citation style step shows the styles built into Paper Writer for your engine. With Typst, add a `.csl` file there with **Add your university’s style file**, or later in **Document Settings › Citations**.
