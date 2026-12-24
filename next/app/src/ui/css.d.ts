import 'react';

declare module 'react' {
  interface CSSProperties {
    '--w'?: number;
    '--limit'?: number;
  }
}
