import { invoke } from "@tauri-apps/api/core";
import { create } from "zustand";
import type { Edition } from "../store/types";

export interface Shelved {
  edition: Edition;
  code: string;
  /** In English. */
  name: string;
  /** Its PDF, below the folder. */
  file: string | null;
  /** The user has said which. */
  chosen: boolean;
  /** It could be one of these. */
  unclear: string[];
}

export interface Shelf {
  folder: string | null;
  books: Shelved[];
  files: string[];
  closed: string[];
}

export interface OpenedBook {
  file: string;
  size: number;
  changed: number;
  /** How far the count of pages is ahead of the printed numbers, if the user has said so. */
  ahead: number | null;
}

/** What is being read. */
export interface Reading {
  file: string;
  title: string;
  /** As it is printed. null: from the beginning. */
  page: number | null;
  /** Marked on that page. */
  find: string;
}

interface Books {
  shelf: Shelf | null;
  /** The list of books is on the screen. */
  listed: boolean;
  reading: Reading | null;
}

/** Where the books are and what is read. What is in them is never in a store: nothing that is saved, sent or
 * printed may have it. */
export const useBooks = create<Books>(() => ({ shelf: null, listed: false, reading: null }));

const ask = async (cmd: string, args: Record<string, unknown> = {}) => useBooks.setState({ shelf: await invoke<Shelf>(cmd, args) });

export const loadShelf = () => ask("book_shelf");
export const setFolder = (folder: string | null) => ask("set_book_folder", { folder });
export const setFile = ({ edition, code }: Shelved, file: string | null) => ask("set_book_file", { edition, code, file });
export const listBooks = () => useBooks.setState({ listed: true });
export const readBook = (reading: Reading) => useBooks.setState({ reading });

/** The end of a path, for showing. */
export const fileName = (file: string) => file.slice(file.lastIndexOf("/") + 1);
