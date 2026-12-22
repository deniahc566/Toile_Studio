// The one gate of v2 ticket 15. A design made from a template follows its recipe until its pieces
// or seams change: then it is plain pieces, and its size, options and details are gone (Undo
// brings them back). The app asks before that change. Every command of every tool, panel and key goes through
// EngineStore, and EngineStore sends it through this gate; the engine says which commands need the
// question (`toile_engine::Engine::detaches_design`).
//
// One command waits for the answer. A drag (a gesture) shows its change while the pointer moves;
// at the release the gate puts the project back, asks, and on "yes" sends the drag again.
// No answer and "Cancel" change nothing.
import type { Command, DesignId, Snapshot } from '../generated/toile_web.js';

export interface DetachHost {
  snapshot(): Snapshot | null;
  /** The engine's answer: ask before this command. */
  detaches(command: Command): boolean;
  /** Sends a command to the engine. `confirmed`: the user said yes to the question for it. False if the engine refused it. */
  apply(command: Command, quiet: boolean, confirmed?: boolean): boolean;
}

/** The change that waits for the answer. */
export interface DetachQuestion {
  /** One command, or a whole drag (beginGesture, its commands, commitGesture). */
  commands: Command[];
  /** What the sender does after the command (select the new seam). */
  later?: () => void;
}

/** A drag while a design follows its template. */
interface Drag {
  live: DesignId[];
  /** The pieces and seams at the start. */
  shape: string;
  commands: Command[];
}

export class DetachGate {
  /** The open question, or null. */
  question: DetachQuestion | null = $state.raw(null);
  #host: DetachHost;
  #drag: Drag | null = null;

  constructor(host: DetachHost) {
    this.#host = host;
  }

  /** Sends `command`, or keeps it for the question. True if the engine has applied it now. */
  send(command: Command, quiet: boolean, later?: () => void): boolean {
    if (command.type === 'newProject') this.clear();
    const question = this.question;
    if (question) {
      // While the question is open nothing changes. A field that still sends (a scrub) keeps its last value.
      if (question.commands.length === 1 && command.type === question.commands[0].type) {
        this.question = { commands: [command], later };
      }
      return false;
    }
    if (command.type === 'commitGesture') return this.#commit(quiet);
    if (command.type === 'cancelGesture') this.#drag = null;
    const drag = this.#drag;
    if (drag) {
      // Undo, redo and a new gesture would commit this one: without an answer, it goes back first.
      if (command.type !== 'undo' && command.type !== 'redo' && command.type !== 'beginGesture') {
        const done = this.#host.apply(command, quiet);
        if (done) drag.commands.push(command);
        return done;
      }
      this.#drag = null;
      if (this.#left(drag)) this.#host.apply({ type: 'cancelGesture' }, true);
    }
    const live = this.#live();
    if (command.type === 'beginGesture') {
      const shape = live.length > 0 ? this.#shape() : '';
      const done = this.#host.apply(command, quiet);
      if (done && live.length > 0) this.#drag = { live, shape, commands: [] };
      return done;
    }
    if (live.length > 0 && this.#host.detaches(command)) {
      this.question = { commands: [command], later };
      return false;
    }
    return this.#host.apply(command, quiet);
  }

  /** "Yes": the change is made, and its design leaves the template (one undo step). */
  confirm(): void {
    const question = this.question;
    if (!question) return;
    this.question = null;
    const one = question.commands.length === 1;
    let done = true;
    for (const command of question.commands) done = this.#host.apply(command, false, one) && done;
    if (done) question.later?.();
  }

  /** "No": nothing changes. */
  cancel(): void {
    this.question = null;
  }

  /** Another project: no question and no drag. */
  clear(): void {
    this.question = null;
    this.#drag = null;
  }

  #commit(quiet: boolean): boolean {
    const drag = this.#drag;
    this.#drag = null;
    if (drag && this.#left(drag)) {
      this.#host.apply({ type: 'cancelGesture' }, quiet);
      this.question = { commands: [{ type: 'beginGesture' }, ...drag.commands, { type: 'commitGesture' }] };
      return false;
    }
    return this.#host.apply({ type: 'commitGesture' }, quiet);
  }

  /** True if the drag took a design off its template, with a change (not a drag back to the start). */
  #left(drag: Drag): boolean {
    const live = this.#live();
    return drag.live.some((id) => !live.includes(id)) && this.#shape() !== drag.shape;
  }

  /** The designs that follow their templates. */
  #live(): DesignId[] {
    const designs = this.#host.snapshot()?.project?.designs ?? [];
    return designs.filter((design) => design.live).map((design) => design.id);
  }

  #shape(): string {
    const project = this.#host.snapshot()?.project;
    return JSON.stringify([project?.pieces, project?.seams]);
  }
}
