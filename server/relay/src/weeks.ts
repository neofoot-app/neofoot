// What the server tells a coach when he enters an official room, and what changes in a single
// week. The game only draws it: a new text or challenge needs a deploy of the relay, not of the game.

export interface BriefItem {
  title: string;
  text: string;
}

export interface RoomBrief {
  /** The game shows each id once per player: changing what matters in the text takes a new one. */
  id: string;
  title: string;
  subtitle: string;
  announcement: BriefItem | null;
  sections: BriefItem[];
}

interface WeekSpecial {
  /** The cash of each coach's club when he takes it, in place of the division's. */
  starting_cash?: number;
  announcement: BriefItem;
}

type Format = "daily" | "lightning";

/** The weeks with something of their own, by `week_id` and only in the weekly league. */
const SPECIALS: Record<string, WeekSpecial> = {
  "2027-W01-POR": {
    starting_cash: 100_000_000,
    announcement: {
      title: "Desafio da semana: quem gasta melhor?",
      text: "Todo técnico começa com 100 milhões em caixa, seja qual for o clube. O dinheiro é igual para todos: vence quem montar o melhor time com ele. Vale só nesta semana.",
    },
  },
};

/** Leagues that go on after their week, by room: when they end, and what their coaches read. */
const EXTENDED: Record<string, { ends_at_unix: number; announcement: BriefItem }> = {
  KZ33RP: {
    ends_at_unix: 1_799_636_400, // Monday 2027-01-11, 00:00 in Brasília
    announcement: {
      title: "Esta liga ganhou mais uma semana",
      text: "O campeonato continua até domingo, 10 de janeiro, com as rodadas mais espaçadas, para terminar jogado até o fim.",
    },
  },
};

export function extendedEnd(code: string): number | null {
  return EXTENDED[code]?.ends_at_unix ?? null;
}

export function weekSpecial(week_id: string | undefined, format: string): WeekSpecial | null {
  return (format === "daily" && week_id && SPECIALS[week_id]) || null;
}

export function roomBrief(room: { code: string; week_id: string; league_name: string; format: Format }): RoomBrief {
  const daily = room.format === "daily";
  const extended = EXTENDED[room.code];
  return {
    id: `${room.week_id}-${room.format}${extended ? "-extended" : ""}`,
    title: room.league_name,
    subtitle: daily ? "Liga Semanal · de segunda a domingo" : "Sala Relâmpago · uma noite",
    announcement: extended?.announcement ?? weekSpecial(room.week_id, room.format)?.announcement ?? null,
    sections: [
      daily
        ? { title: "Campeonato", text: "Uma temporada da liga, com até 20 técnicos por sala. Os outros clubes ficam com o computador." + (extended ? "" : " Termina no domingo.") }
        : { title: "Campeonato", text: "Uma temporada inteira na mesma noite, com até 20 técnicos por sala. Depois que começa, ninguém mais entra." },
      daily
        ? { title: "Rodadas", text: "Das 10h às 23h, no horário de Brasília, sempre na hora marcada. Escale quando puder e pode fechar o jogo." }
        : { title: "Rodadas", text: "Uma a cada 3 minutos, com 30 segundos no intervalo para substituições." },
      { title: "Se você faltar", text: "O assistente técnico escala por você e a rodada acontece. Ninguém perde o clube por ficar fora." },
      { title: "Mercado", text: "Entre técnicos, a oferta precisa ficar entre 65% e 165% do valor de mercado do jogador." },
      { title: "Ranking", text: "No fim da temporada, todos pontuam pela posição. O campeão ganha 100 pontos a mais, o top 4 ganha 35, e terminar acima do esperado para o seu clube também vale pontos." },
    ],
  };
}
