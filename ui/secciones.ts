import type { Seccion } from "./Panel.svelte";
import { plano, type Categoria, type Sonido } from "./tipos.ts";

/** `categoria` falta en las secciones donde no se puede soltar un audio. */
export type Grupo = Seccion & { sonidos: Sonido[]; categoria?: Categoria };

const MAS_USADOS = 8;

export const masUsados = (sonidos: Sonido[]) =>
  sonidos
    .filter((s) => s.usos > 0 && !s.perdido)
    .sort((a, b) => b.usos - a.usos)
    .slice(0, MAS_USADOS)
    .map((s) => s.id);

/** `usados` llega ya ordenado: quien llama decide cuándo cambia, para no mover botones bajo el dedo. */
export function agrupar(sonidos: Sonido[], categorias: Categoria[], usados: string[], busqueda: string): Grupo[] {
  if (busqueda.trim()) {
    const hallados = sonidos.filter((s) => plano(s.nombre).includes(plano(busqueda)));
    return hallados.length ? [{ id: "busqueda", nombre: "Resultados de la búsqueda", dibujo: "nota", sonidos: hallados }] : [];
  }
  const favoritos = sonidos.filter((s) => s.favorito);
  const usadas = usados.flatMap((id) => sonidos.find((s) => s.id === id) ?? []);
  const sueltos = sonidos.filter((s) => !s.categoria);
  return [
    ...(favoritos.length ? [{ id: "favoritos", nombre: "Favoritos", dibujo: "estrella" as const, sonidos: favoritos }] : []),
    ...(usadas.length ? [{ id: "usados", nombre: "Más usados", dibujo: "barras" as const, sonidos: usadas }] : []),
    ...categorias.map((c) => ({ ...c, categoria: c, sonidos: sonidos.filter((s) => s.categoria === c.id) })),
    ...(sueltos.length ? [{ id: "sueltos", nombre: "Sin categoría", dibujo: "nota" as const, sonidos: sueltos }] : []),
  ];
}
