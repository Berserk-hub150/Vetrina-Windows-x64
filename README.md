# Vetrina 0.1 · Client indipendente per Microsoft Store

**[Scarica Vetrina per Windows x64](https://github.com/Berserk-hub150/Vetrina-Windows-x64/raw/refs/heads/main/Vetrina-Windows-x64.zip)** · [Checksum SHA-256](SHA256SUMS)

Windows x64 con Edge e WinGet aggiornato. Estrai la cartella e apri Vetrina.exe. Puoi anche compilare i sorgenti con Rust stable tramite `cargo build --release`. Il programma non è firmato digitalmente.

Al primo uso esegui in PowerShell `winget search Spotify --source msstore` per verificare la disponibilità di WinGet e leggere le condizioni di Microsoft. Se manca WinGet, aggiorna [Programma di installazione app](https://apps.microsoft.com/detail/9nblggh4nns1).

- Esplora include 16 schede curate. Le icone vengono richieste al CDN Microsoft e possono essere sostituite da iniziali. Le descrizioni sono estratti statici o sintesi.
- Cerca con Ctrl+K e Invio. I risultati aggiuntivi arrivano da WinGet. Per i risultati che non rientrano nella selezione iniziale viene usata una lettera come icona.
- Installate e Aggiornamenti dipendono dai pacchetti che WinGet associa alla fonte msstore. Il parser riconosce ID alfanumerici da 12 o 14 caratteri. Per altri formati consulta l’output integrale.
- Controlla ID, autore e pacchetto prima di confermare. Per acquisti, accesso, condizioni aggiuntive e licenze usa la scheda ufficiale. Nessuna accettazione automatica delle condizioni.
- Il backend Rust apre una finestra Edge in modalità app o il browser predefinito. Il server ascolta solo su localhost con porta casuale e chiave di sessione. Si chiude dopo circa 150 secondi senza segnale dalla finestra e senza comandi in corso. Se la sessione scade, riapri l’eseguibile.

## Riproducibilità

`cargo test` controlla la costruzione dei comandi e il rifiuto degli ID non validi. Nessuna dipendenza Cargo esterna. Interfaccia HTML, CSS e JavaScript incorporata nel binario Rust. La build x64 è stata prodotta su Linux con target x86_64-pc-windows-gnu. Le operazioni WinGet e la finestra nativa richiedono verifica su Windows.

## Analisi REA

Ho usato [REA 7.2.0](https://github.com/morluto/rea) sul primo segmento HTML della [pagina italiana di Windows Terminal](https://apps.microsoft.com/detail/9n0dx20hk701?hl=it-IT&gl=IT). Comando sul file salvato localmente:

```
rea inspect-file-strings store.html --length 15000 --encodings utf-8 --format json --detail complete
```

SHA-256 del documento esaminato: 12c99873c98b775c2cf0d899500d65b7444f8a1f1a78c7b257e7b69717ff7983.
REA ha mostrato i metadati pubblici og:url, og:title, og:description, og:image e og:locale. La selezione iniziale usa questo schema. Nessuna analisi del binario Microsoft Store. Per la ricerca e la gestione dei pacchetti il client usa [WinGet](https://learn.microsoft.com/windows/package-manager/winget/).
