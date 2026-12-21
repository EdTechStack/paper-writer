/** Curated launch quotes (00A): short, attributed lines about writing. The first is the design's. */
export type Quote = { text: string; author: string };

export const QUOTES: readonly Quote[] = [
  { text: "Start writing, no matter what. The water does not flow until the faucet is turned on.", author: "Louis L’Amour" },
  { text: "You can always edit a bad page. You can’t edit a blank page.", author: "Jodi Picoult" },
  { text: "The first draft is just you telling yourself the story.", author: "Terry Pratchett" },
  { text: "I write to discover what I know.", author: "Flannery O’Connor" },
  { text: "There is no great writing, only great rewriting.", author: "Louis D. Brandeis" },
  { text: "Begin with what you know, and stop when the argument is complete.", author: "Mira Harrow" },
  { text: "Fill your paper with the breathings of your heart.", author: "William Wordsworth" },
  { text: "Either write something worth reading or do something worth writing.", author: "Benjamin Franklin" },
  { text: "One day I will find the right words, and they will be simple.", author: "Jack Kerouac" },
  { text: "If there’s a book that you want to read, but it hasn’t been written yet, then you must write it.", author: "Toni Morrison" },
  { text: "Easy reading is damn hard writing.", author: "Nathaniel Hawthorne" },
  { text: "The scariest moment is always just before you start.", author: "Stephen King" },
];

export function pickQuote(random: () => number = Math.random): Quote {
  return QUOTES[Math.floor(random() * QUOTES.length) % QUOTES.length]!;
}
