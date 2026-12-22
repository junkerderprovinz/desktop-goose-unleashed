// A failure the page can put into words: id names the sentence, params fill it in.
export class Problem extends Error {
  constructor(id, params = {}) {
    super(id);
    this.id = id;
    this.params = params;
  }
}

export function within(ms, promise, problem) {
  let timer;
  const late = new Promise((_, reject) => (timer = setTimeout(() => reject(problem), ms)));
  return Promise.race([promise, late]).finally(() => clearTimeout(timer));
}
