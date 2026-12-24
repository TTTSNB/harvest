// An amount as he thinks of it (W3 section 6): paid out "$12.50", received "+$12.50", and read
// aloud as "received". The plus is the sign without colour; the sound is for a screen reader.
import { shownAmount } from '../../format';

export function Money({ amount }: { amount: string }) {
  const { text, spoken } = shownAmount(amount);
  if (text === spoken) return <>{text}</>;
  return (
    <>
      <span aria-hidden="true" className="in">
        {text}
      </span>
      <span className="sr">{spoken}</span>
    </>
  );
}
