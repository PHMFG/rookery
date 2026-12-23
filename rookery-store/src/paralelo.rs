use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

pub type Progresso<'a> = &'a (dyn Fn(usize, usize) + Sync);

pub fn em_paralelo<T: Sync, R: Send>(
    lista: &[T],
    progresso: Progresso<'_>,
    fazer: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let (proximo, feitos) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let linhas = thread::available_parallelism()
        .map_or(4, usize::from)
        .min(lista.len());
    let trabalhar = || {
        let mut respostas = Vec::new();
        loop {
            let numero = proximo.fetch_add(1, Ordering::Relaxed);
            let Some(peca) = lista.get(numero) else {
                return respostas;
            };
            respostas.push((numero, fazer(peca)));
            progresso(feitos.fetch_add(1, Ordering::Relaxed) + 1, lista.len());
        }
    };
    let mut respostas: Vec<(usize, R)> = thread::scope(|escopo| {
        let tarefas: Vec<_> = (0..linhas).map(|_| escopo.spawn(trabalhar)).collect();
        tarefas
            .into_iter()
            .flat_map(|tarefa| match tarefa.join() {
                Ok(parte) => parte,
                Err(queda) => std::panic::resume_unwind(queda),
            })
            .collect()
    });
    respostas.sort_by_key(|(numero, _)| *numero);
    respostas
        .into_iter()
        .map(|(_, resposta)| resposta)
        .collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn respostas_saem_na_ordem_da_lista() {
        let lista: Vec<usize> = (0..500).collect();
        let dobro = em_paralelo(&lista, &|_, _| {}, |numero| numero * 2);
        assert!(
            dobro
                .iter()
                .enumerate()
                .all(|(posicao, valor)| *valor == posicao * 2)
        );
    }
}
