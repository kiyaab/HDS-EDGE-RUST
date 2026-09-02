import type { Metadata } from 'next';
import './globals.css';

export const metadata: Metadata = {
  title: 'HUNDAF EDGE — Enterprise API Gateway & Traffic Management',
  description: 'Control Every Request. Protect Every Service. High-performance Rust-powered intelligent API gateway.',
};

export default function RootLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  );
}
