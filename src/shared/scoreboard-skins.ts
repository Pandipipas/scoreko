import type { OverlaySkinMeta } from './overlay-skins';

export const scoreboardSkins: readonly OverlaySkinMeta[] = [
  {
    id: 'opeik-runback',
    name: 'opeik/runback',
    author: 'opeik',
    description: 'Classic runback-inspired fighting game scoreboard',
  },
  {
    id: 'scoreko',
    name: 'Scoreko',
    author: 'Scoreko',
    description: 'Modern dark esports broadcast scoreboard with Scoreko accents',
    adaptations: [
      {
        id: 'scoreko-tekken-8',
        slug: 'tekken-8',
        name: 'TEKKEN 8',
        author: 'Scoreko',
        description: 'Scoreko scoreboard tailored for Tekken 8 top HUD alignment',
      },
      {
        id: 'scoreko-street-fighter-6',
        slug: 'street-fighter-6',
        name: 'Street Fighter 6',
        author: 'Scoreko',
        description: 'Scoreko scoreboard tailored for Street Fighter 6 top HUD alignment',
      },
      {
        id: 'scoreko-2xko',
        slug: '2xko',
        name: '2XKO',
        author: 'Scoreko',
        description: 'Scoreko scoreboard tailored for 2XKO top HUD alignment and duo teams',
      },
    ],
  },
];
