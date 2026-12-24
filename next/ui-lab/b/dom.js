// Small DOM helpers.

/** el('button', { class: 'x', onclick }, 'text', child) */
export function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [name, value] of Object.entries(props)) {
    if (value === undefined || value === false || value === null) continue;
    if (name.startsWith('on')) node.addEventListener(name.slice(2), value);
    else node.setAttribute(name, value === true ? '' : value);
  }
  node.append(...children.flat().filter((c) => c !== null && c !== undefined && c !== false));
  return node;
}

export const button = (text, onclick, props = {}) => el('button', { type: 'button', ...props, onclick }, text);

/** Sentence parts as text and keycaps. */
export const chips = (parts) => parts.map((p) => (typeof p === 'string' ? p : el('kbd', {}, p.key)));
