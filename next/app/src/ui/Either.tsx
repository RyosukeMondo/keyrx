// One of two texts, in room for the longer one. A click takes the focus from
// a field first, and its text changes then: what the mouse is on must not move
// away before the button is let go, or there is no click.
interface Props {
  one: boolean;
  yes: string;
  no: string;
}

export const Either = ({ one, yes, no }: Props) => (
  <span className="either" data-other={one ? no : yes}><span>{one ? yes : no}</span></span>
);
