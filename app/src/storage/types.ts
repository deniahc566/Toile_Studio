// The projects that the browser keeps (OPFS). The engine makes and reads the bytes of a project
// (a .toile file); the storage only keeps them, with the name and time for the project list.

/** One project in storage, as the Open project dialog lists it. */
export interface ProjectInfo {
  /** A storage ID ("p" + letters and digits). Not the name: two projects can have the same name. */
  id: string;
  name: string;
  /** When Toile last saved it, ms since 1970 (Date.now()). */
  modified: number;
}

export interface StoredProject {
  info: ProjectInfo;
  /** The .toile file of the last save. */
  bytes: Uint8Array;
}

/**
 * Keeps projects. All methods are async and run in the order of the calls. An error has a message
 * for the user.
 */
export interface ProjectStorage {
  /** All projects, the last saved first. */
  list(): Promise<ProjectInfo[]>;
  /** The last save of a project. Throws if it is not there or damaged. */
  read(id: string): Promise<StoredProject>;
  /** Saves a project (a new one or a new version). A failed write keeps the save before it. */
  write(id: string, name: string, bytes: Uint8Array): Promise<ProjectInfo>;
  /** Deletes a project. No error if it is not there. */
  remove(id: string): Promise<void>;
  /** The project that was open last, if any (it can be deleted since). */
  lastOpened(): Promise<string | null>;
  setLastOpened(id: string | null): Promise<void>;
}

/** Storage IDs are also file names: only these characters. */
export const PROJECT_ID = /^[a-z0-9-]{1,64}$/;

/** A new storage ID: time and randomness, in file-name characters. */
export function newProjectId(): string {
  const random = new Uint32Array(2);
  crypto.getRandomValues(random);
  return `p${Date.now().toString(36)}-${[...random].map((n) => n.toString(36)).join('')}`;
}
