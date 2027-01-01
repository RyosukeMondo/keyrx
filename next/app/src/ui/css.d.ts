import 'react';

declare module 'react' {
  interface CSSProperties {
    '--w'?: number;
    '--u'?: string;
    '--limit'?: number;
  }
}
