export const sampleTracks = [
  { id: 'blue-hour', title: 'Blue Hour', artist: 'Miku Music', album: 'A little escape', duration: 218, art: '/art/miku.webp', local: false },
  { id: 'neon', title: 'Neon Afterglow', artist: 'Night Tapes', album: 'Tokyo after dark', duration: 196, art: '/art/city.webp', local: false },
  { id: 'bloom', title: 'Sakura Dreams', artist: 'Yume', album: 'Soft bloom', duration: 243, art: '/art/bloom.webp', local: false },
  { id: 'ocean', title: 'Stay a Little Longer', artist: 'Coastal Club', album: 'Ocean eyes', duration: 187, art: '/art/ocean.webp', local: false },
  { id: 'sky', title: 'Somewhere, Someday', artist: 'Sora', album: 'Daydream', duration: 224, art: '/art/sky.webp', local: false },
  { id: 'sunset', title: 'Last Light', artist: 'Miku Music', album: 'Golden hour', duration: 204, art: '/art/sunset.webp', local: false },
];

export const mixes = [
  { id: 'daily', title: 'Miku Daily Mix', description: 'Một chút J-pop, một chút mơ mộng.', art: '/art/miku.webp', label: 'DAILY MIX', category: 'music', ids: ['blue-hour', 'bloom', 'sky'], tint: '#64c7c0' },
  { id: 'night', title: 'Tokyo After Dark', description: 'Lạc giữa những ánh đèn thành phố.', art: '/art/city.webp', label: 'AFTER HOURS', category: 'music', ids: ['neon', 'blue-hour', 'sunset'], tint: '#d7a6f5' },
  { id: 'bloom', title: 'Soft Bloom', description: 'Những giai điệu dịu dàng như nắng.', art: '/art/bloom.webp', label: 'SLOW MORNINGS', category: 'music', ids: ['bloom', 'sky', 'ocean'], tint: '#f1b4bb' },
  { id: 'focus', title: 'In My Own World', description: 'Đeo tai nghe. Để thế giới chậm lại.', art: '/art/mountains.webp', label: 'DEEP FOCUS', category: 'focus', ids: ['sky', 'ocean', 'blue-hour'], tint: '#b7c5e0' },
  { id: 'coast', title: 'Ocean State of Mind', description: 'Mang theo một chút bình yên.', art: '/art/ocean.webp', label: 'EASY LISTENING', category: 'focus', ids: ['ocean', 'sunset', 'sky'], tint: '#b4d5dc' },
];

export const playlists = [
  { id: 'liked', title: 'Bài hát đã thích', subtitle: 'Playlist', art: null, special: true, pinned: true },
  { id: 'daily', title: 'Miku Daily Mix', subtitle: 'Playlist · Miku Music', art: '/art/miku.webp', pinned: true },
  { id: 'night', title: 'Tokyo After Dark', subtitle: 'Playlist · Miku Music', art: '/art/city.webp', pinned: true },
  { id: 'bloom', title: 'Soft Bloom', subtitle: 'Playlist · Miku Music', art: '/art/bloom.webp' },
  { id: 'focus', title: 'In My Own World', subtitle: 'Playlist · Miku Music', art: '/art/mountains.webp' },
  { id: 'local', title: 'Nhạc trên thiết bị', subtitle: 'Thư viện offline', art: null, local: true },
];
