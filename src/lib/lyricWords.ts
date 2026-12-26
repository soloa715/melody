// The words that light up in the lyrics: what they're about, their colour, and an effect
// that acts out their meaning ("fall" falls, "cold" shivers, "spin" spins).
//
// Words are compared without accents, vowel marks and the Arabic article (see
// `normWord`), and common endings are taken off, so "burn" also covers "burns",
// "burned", "burning" and "burnin'". To add a word, put it in the group it fits;
// spelling out an ending is only needed when it changes the word ("fell", "flown").

/** Each has a matching `.fx-…` rule in LyricView.svelte. */
export const EFFECTS = [
  ...['land', 'heartbeat', 'pop', 'flicker', 'burst', 'shimmer', 'twinkle', 'gleam', 'glow'],
  ...['drift', 'fade', 'sink', 'drip', 'crack', 'hop', 'spin', 'dash', 'swing', 'wave', 'ripple'],
  ...['rattle', 'quake', 'lift', 'soar', 'drop', 'shiver', 'grow', 'shrink', 'tick', 'giggle'],
  ...['blink', 'sway', 'stretch', 'zap', 'dizzy', 'leave', 'arrive', 'march'],
] as const;
export type Effect = (typeof EFFECTS)[number];

export interface WordGroup {
  color: string;
  effect: Effect;
  words: string;
}

export const GROUPS: WordGroup[] = [
  // ---------- love ----------
  {
    color: '#ff6f9f',
    effect: 'heartbeat',
    words: `love lover heart heartbeat adore passion desire romance valentine soul soulmate
      amor amar amo corazon querer quiero alma pasion amour coeur aimer aime ame
      حب احب بحب بحبك احبك تحبني يحبني قلب قلبي قلوب عشق عاشق اعشق غرام هوي هواك روح روحي عمري حياتي شوق اشتقت
      مشتاق وحشتني`,
  },
  {
    color: '#ff8fb8',
    effect: 'pop',
    words: `kiss hug lips cuddle beso besar labios abrazo baiser bisou levres بوسه بوس شفايف حضن حضنك`,
  },
  {
    color: '#ff9ec7',
    effect: 'glow',
    words: `baby babe darling honey dear beautiful pretty gorgeous lovely sexy cute sugar sweet
      sweetheart sweeter candy cherry lady carino querida querido hermosa hermoso bella bello linda
      bonita dulce mami cherie cheri belle doux حبيبي حبيبتي حبيب حبيبه حبايب جميل جميله حلو حلوه
      غالي غاليه سكر عسل`,
  },
  {
    color: '#ff86c8',
    effect: 'sway',
    words: `hold holding touch embrace arms closer together tender gentle juntos ensemble
      ايدك ايدي لمسه سوا معا`,
  },
  // ---------- fire ----------
  {
    color: '#ff7a2f',
    effect: 'flicker',
    words: `fire burn burnt flame hot heat ignite blaze blazing torch candle hell smoke smoky ash
      fever fuego quemar arder ardiente llama caliente infierno feu bruler brulant flamme enfer
      chaud نار ناري لهيب حريق جمر حرق شعله دخان جهنم شمعه`,
  },
  {
    color: '#ff5a2a',
    effect: 'burst',
    words: `explode explosion dynamite bomb boom bang blast burst firework fireworks rocket gun shoot shot bullet
      trigger explotar bomba bala exploser bombe balle انفجار قنبله رصاص`,
  },
  // ---------- night and dreams ----------
  {
    color: '#9a8cff',
    effect: 'fade',
    words: `night tonight midnight dark darkness darker shadow evening ghost haunt invisible
      disappear vanish fade noche oscuro oscuridad sombra fantasma nuit sombre ombre fantome
      ليل ليله ليالي ظلام ظل عتمه مسا شبح سهر سهران`,
  },
  {
    color: '#b59bff',
    effect: 'drift',
    words: `dream dreamer sleep asleep lullaby cloud float drift moon moonlight sueno sonar dormir
      luna nube reve rever lune nuage حلم احلام احلم نوم نايم قمر غيم غيمه خيال`,
  },
  // ---------- light ----------
  {
    color: '#ffd257',
    effect: 'shimmer',
    words: `light shine shone shining sun sunny sunshine sunlight sunrise sunset summer bright brighter glow lucky rainbow
      morning dawn daylight luz sol brillar brillo verano amanecer soleil lumiere briller ete matin
      شمس نور ضوء ضي صباح صبح فجر صيف`,
  },
  {
    color: '#ffe48a',
    effect: 'twinkle',
    words: `star starlight stars diamond sparkle glitter jewel pearl crystal silver galaxy universe
      estrella estrellas diamante etoile diamant نجم نجوم نجمه الماس لولو كون`,
  },
  {
    color: '#ffc83d',
    effect: 'gleam',
    words: `gold golden money cash rich dollar million billion treasure fame famous oro dinero rico
      plata argent riche ذهب فلوس مال مليون دهب`,
  },
  {
    color: '#ffe95c',
    effect: 'zap',
    words: `lightning bolt electric electricity shock spark neon laser rayo relampago electrico eclair
      electrique برق كهرباء`,
  },
  // ---------- sadness ----------
  {
    color: '#6fa8ff',
    effect: 'sink',
    words: `sad sadness sorrow sorry lonely alone lonesome regret miss missed missing misery blue
      blues grief mourn hopeless empty suffer solo sola soledad triste tristeza perdon extranar
      seul seule solitude desole vide حزن حزين حزينه وحيد وحيده وحدي لوحدي ندم اسف فراق وحده`,
  },
  {
    color: '#7cc0ff',
    effect: 'drip',
    words: `cry cried cries tear tears teardrop rain rainy raining weep wept bleed blood drop llorar
      lloro llorando lagrima lluvia sangre pleurer pleure larme pluie دموع دمعه دمع بكاء ابكي بكيت
      مطر شتا دم`,
  },
  {
    color: '#8aa0ff',
    effect: 'crack',
    words: `break broke broken breaking heartbreak heartbroken pain hurt hurting scar wound shatter torn tore
      damage dolor duele herida roto rota romper douleur mal blesse brise casser وجع الم جرح جروح
      مجروح مكسور كسر كسرت موجوع`,
  },
  {
    color: '#93a4bd',
    effect: 'leave',
    words: `goodbye bye leave leaving left gone away lost lose apart farewell adios irse perdido
      perdida lejos adieu partir parti perdu loin وداع رحل رحلت راح ضاع ضايع بعيد سافر غياب غايب`,
  },
  {
    color: '#a3a3b8',
    effect: 'fade',
    words: `die died dying dead death grave morir muerte muerto mourir mort موت اموت ميت`,
  },
  // ---------- movement ----------
  {
    color: '#4fe08d',
    effect: 'hop',
    words: `dance dancing dancer jump bounce party groove move moving bailar baila bailando bailamos
      saltar fiesta mover danser danse sauter fete bouger رقص ارقص نرقص ترقص يلا حفله`,
  },
  {
    color: '#45e0b0',
    effect: 'spin',
    words: `spin spun turn round around twist roll rolling circle world whirl girar vuelta mundo
      tourner tourne monde لف دور يدور دنيا عالم`,
  },
  {
    color: '#5fe36f',
    effect: 'dash',
    words: `run ran running runaway race racing chase fast faster speed rush drive driving hurry
      car correr corre rapido courir cours vite اركض ركض اجري سريع سرعه`,
  },
  {
    color: '#7fd98c',
    effect: 'march',
    words: `walk walking road street step highway journey travel path caminar camino calle marcher
      chemin rue route طريق دربي درب شارع مشيت امشي خطوه رحله`,
  },
  {
    color: '#63e6be',
    effect: 'swing',
    words: `music song sing sang sung singing melody rhythm beat guitar piano drum radio bass musica
      cancion cantar ritmo musique chanson chanter موسيقي اغنيه اغاني غني اغني يغني لحن عود طبله`,
  },
  // ---------- water ----------
  {
    color: '#3fd0e6',
    effect: 'wave',
    words: `ocean sea wave beach shore surf sail boat ship mar ola playa barco mer vague plage bateau
      بحر موج امواج شط مركب`,
  },
  {
    color: '#54c7f2',
    effect: 'ripple',
    words: `water river swim swam drown flood lake pour drink whiskey wine agua rio nadar vino eau
      riviere nager vin ماء مي ميه نهر سباحه غرق غرقان نيل`,
  },
  // ---------- loud ----------
  {
    color: '#ff5a52',
    effect: 'rattle',
    words: `scream shout loud louder yell anger angry rage hate mad fight fought war battle enemy
      gritar grito odio guerra pelea crier cri haine colere صراخ صرخه اصرخ حرب غضب كره اكره معركه`,
  },
  {
    color: '#ff6a4d',
    effect: 'quake',
    words: `thunder storm crash earthquake shake shook destroy ruin hurricane tornado monster beast
      trueno tormenta terremoto tonnerre tempete رعد عاصفه زلزال وحش`,
  },
  {
    color: '#ff78d2',
    effect: 'dizzy',
    words: `crazy insane wild drunk dizzy madness drug addicted addict poison confused loco
      loca locura borracho veneno fou folle folie ivre جنون مجنون مجنونه سكران سم`,
  },
  {
    color: '#e0455a',
    effect: 'rattle',
    words: `devil demon evil sin danger dangerous afraid scared fear nightmare diablo peligro miedo
      pecado diable peur danger شيطان خوف خايف خطر ذنب كابوس`,
  },
  // ---------- up and down ----------
  {
    color: '#8fdcff',
    effect: 'soar',
    words: `fly flew flown flying wings bird butterfly eagle free freedom volar vuela alas pajaro
      libre libertad voler ailes oiseau liberte طير اطير طاير عصفور جناح حر حره حريه`,
  },
  {
    color: '#a5e3ff',
    effect: 'lift',
    words: `sky skies heaven high higher rise risen angel paradise climb top mountain god pray prayer holy
      cielo angel paraiso subir dios ciel ange paradis monter dieu سماء سما ملاك جنه فوق جبل الله رب
      يارب دعاء`,
  },
  {
    color: '#b18cff',
    effect: 'drop',
    words: `fall fell fallen falling down drowning low lower under underground caer caigo abajo
      tomber tombe bas وقع وقعت نزل تحت سقط`,
  },
  // ---------- cold and wind ----------
  {
    color: '#a9ecff',
    effect: 'shiver',
    words: `cold colder ice icy freeze froze frozen snow winter chill shiver tremble december frio hielo
      nieve invierno froid glace neige hiver برد بارد ثلج شتاء جليد`,
  },
  {
    color: '#b8e6d0',
    effect: 'drift',
    words: `wind breeze blow air breathe breath feather viento aire respirar vent respirer souffle
      هوا هواء ريح رياح نسيم نفس`,
  },
  // ---------- size and strength ----------
  {
    color: '#ffb03a',
    effect: 'grow',
    words: `big bigger strong stronger power powerful king queen crown hero champion giant legend
      win winner victory proud fuerte grande poder rey reina fort force roi reine قوي قويه قوه
      ملك ملكه بطل كبير تاج فخر`,
  },
  {
    color: '#c3c9d6',
    effect: 'shrink',
    words: `small little tiny quiet silence silent whisper hush secret hide hidden pequeno silencio
      secreto petit silence صغير صغيره سكوت صمت سر همس ساكت`,
  },
  // ---------- time ----------
  {
    color: '#e8c39e',
    effect: 'tick',
    words: `time clock hour minute second tomorrow yesterday today memory remember forget
      forgot forgotten past future wait waiting tiempo hora manana ayer hoy recuerdo olvidar temps heure
      demain hier souvenir oublier وقت زمان زمن ساعه دقيقه بكره امبارح اليوم ذكري ذكريات نسيت
      انسي نسيان انتظر`,
  },
  {
    color: '#f0c987',
    effect: 'stretch',
    words: `forever always eternal eternity endless infinity infinite siempre eterno toujours
      eternel للابد الابد دايما دائما طويل طول`,
  },
  // ---------- joy ----------
  {
    color: '#ffdf5e',
    effect: 'giggle',
    words: `happy happiness happier smile smiling laugh laughing laughter joy fun funny celebrate
      feliz felicidad alegria sonrisa reir heureux heureuse bonheur sourire rire joie فرح فرحان
      فرحه سعيد سعاده ضحك ضحكه اضحك ابتسامه عيد`,
  },
  {
    color: '#ffb366',
    effect: 'arrive',
    words: `home house welcome return hello family mother mama father casa hogar volver vuelve
      familia madre maison retour famille mere بيت بيتي دار رجع رجعت ارجع اهل اهلا امي ابي وطن`,
  },
  // ---------- nature, eyes, magic ----------
  {
    color: '#ff8fa3',
    effect: 'sway',
    words: `flower rose bloom garden petal tulip lily flor rosa jardin fleur ورد ورده زهر زهره
      زهور ياسمين حديقه`,
  },
  {
    color: '#74d67c',
    effect: 'sway',
    words: `tree forest leaf leaves grass spring jungle arbol bosque primavera arbre foret
      printemps شجر شجره غابه ربيع زيتون`,
  },
  {
    color: '#7fe0d4',
    effect: 'blink',
    words: `eye eyes look see watch stare blind mirror ojo mirar mirada espejo yeux regard regarder
      miroir عين عينك عينيك عيون عيونك عيوني نظره شوف مرايه`,
  },
  {
    color: '#d48cff',
    effect: 'twinkle',
    words: `magic magical spell miracle wonder wonderful fantasy mystery wish magia milagro deseo
      magie miracle سحر ساحر معجزه امنيه`,
  },
  // ---------- colours look like themselves ----------
  { color: '#ff4d4d', effect: 'glow', words: 'red rojo roja rouge احمر حمرا' },
  { color: '#4d8dff', effect: 'glow', words: 'azul bleu ازرق زرقا' },
  { color: '#45d16b', effect: 'glow', words: 'green verde vert اخضر خضرا' },
  { color: '#ffe14d', effect: 'glow', words: 'yellow amarillo jaune اصفر صفرا' },
  { color: '#ff9ad5', effect: 'glow', words: 'pink زهري وردي' },
  { color: '#b26bff', effect: 'glow', words: 'purple violet morado بنفسجي' },
  { color: '#ff9f40', effect: 'glow', words: 'orange برتقالي' },
];
