// The projects that the browser keeps (OPFS). The engine makes and reads the bytes of a project
// (a .toile file); the storage only keeps them, with the name and time for the project list.
// The same storage keeps "My fabrics" (ticket 35): the fabrics of the user, for all projects.
import type { FabricMeasurements, FabricProperties, Quilt } from '../generated/toile_web.js';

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

/**
 * A fabric in "My fabrics" (ticket 35): what a project fabric has (`FabricSnapshot`), without the
 * project's IDs and pieces. The engine checks the values when the fabric goes into a project.
 */
export interface MyFabric {
  /** A storage ID ("f" + letters and digits). Not the name: two fabrics can have the same name. */
  id: string;
  name: string;
  /** `#rrggbb`. */
  color: string;
  properties: FabricProperties;
  /** The key of the library fabric that it comes from, or null. */
  preset: string | null;
  /** What the user measured (ticket 26), or null. */
  measurements: FabricMeasurements | null;
  /** A quilted fabric's pattern (v2 ticket 36), or absent. */
  quilt?: Quilt;
  /** When it went into My fabrics, ms since 1970 (Date.now()). */
  added: number;
}

/** Keeps My fabrics. All methods are async and run in the order of the calls. */
export interface FabricStorage {
  /** All fabrics, in the order they were added. */
  listFabrics(): Promise<MyFabric[]>;
  /** Adds a fabric (or replaces the one with the same ID). */
  putFabric(fabric: MyFabric): Promise<void>;
  /** Gives a fabric another name. No error if it is not there. */
  renameFabric(id: string, name: string): Promise<void>;
  /** Deletes a fabric. No error if it is not there. */
  removeFabric(id: string): Promise<void>;
}

/** A new ID for a fabric in My fabrics: time and randomness. */
export function newFabricId(): string {
  const random = new Uint32Array(2);
  crypto.getRandomValues(random);
  return `f${Date.now().toString(36)}-${[...random].map((n) => n.toString(36)).join('')}`;
}
