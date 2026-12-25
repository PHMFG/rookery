Search by meaning: "cats" finds the photo of a cat named `IMG_0042.png`.

It has two parts. The `Client` is light and lives inside the app. The `rookery-indexer` program loads the model, reads text and images, and answers. It starts on the first request, serves every app of the same library, and quits by itself after two minutes without use, which frees the memory.

```no_run
use rookery_indexer::{Client, Content, ItemKey, NewItem, Candidates};

let client = Client::new("/path/to/library", "/path/to/model");
let cat = ItemKey::from([1; 16]);
client.index(&[NewItem {
    item: cat,
    content: Content::Image("/path/to/cat.png".into()),
}])?;

for found in client.search("cats", 50, Candidates::All)? {
    println!("{} {}", found.item, found.similarity);
}
# Ok::<(), rookery_indexer::Error>(())
```

Every request waits for the answer. Call it off the thread that draws the screen.

## In the app

Use it without default features, so the model does not come along: `rookery-indexer = { …, default-features = false }`. The program goes next to the app's executable. If it is somewhere else, point to it with `Client::with_program`.

| When | What to do |
| :- | :- |
| The app opens | `missing` says which items do not have a vector yet. Send those to `index` |
| An item is added or changes | `index`. The queue is saved to disk and continues after a crash |
| An item is removed | `forget` |
| An item loses its note and tags | `forget_description`. The image stays |
| The person opens search | `warm_up`, so the model is ready by the first phrase |
| `Failure::ModelMissing` | Show only text search and filters. The queue waits for the model |
| After installing the model | `verify_model` compares the checksums of the files |

If you use the Rookery library, you do not need to set this up by hand: the `Client` is already a `SemanticIndex` of `rookery-search`, and `bring_up_to_date` takes care of the table above.

`status` counts the items that are ready and those in the queue, and lists the damaged ones with the reason. A damaged file does not hold up the others. To try again, send it once more.

An item can have an image and a text at the same time. Each one is a separate reading, and the item appears once, with the better of the two scores. Sending the same content again after it has been read costs nothing.

`Candidates::Only` searches only the items given, to combine the search with folders and filters. Similarity goes up to 1. Near zero means there is nothing in common, and a good result usually passes 0.14.

## Other `Client` functions

| To | Function |
| :- | :- |
| Get the vector of a phrase, of a new file, or of an item already read | `phrase_vector`, `content_vector`, `stored_vector` |
| Get the items closest to a vector | `nearest` |
| Change how long the program stays open without use | `with_idle_timeout`, two minutes by default |
| Change how long a request can take | `with_timeout`, thirty seconds by default |

`ItemKey` is the 16 bytes of the item, with `bytes` to read them back.

## Change the model

`run_program` is the whole program: it takes a function that opens the model and returns an `Embedder`, and it calls that `Embedder` with `embed_phrase`, `embed_text`, and `embed_image`. `Model::open` returns the one for EmbeddingGemma 2. The tests use a fake one, which answers right away. `DecodedImage::colors` hands over the image already scaled down, in red, green, and blue.

## Limits

- It reads as an image anything that `rookery-preview` opens: photos, video, 3D models, PDF, and fonts. From a GIF or a video, it reads only one frame.
- With `Content::Document`, it also reads the beginning of the text of PDF, TXT, and Markdown files.
- From a text, it reads the first 2,048 words as the model counts them, about three pages. Split longer texts.
- It needs a Mac with Apple silicon.

## In the library folder

| Name | What it holds |
| :- | :- |
| `vetores.db` | The vectors and the queue. With the program closed, you can delete it: `missing` returns everything and it can be rebuilt |
| `indexador.trava` | Ensures only one program per library |
| `indexador.sock` | The connection with the apps. If the path is too long or the disk does not accept it, it goes in the temporary folder |

## The model

EmbeddingGemma 2, by Google, in two files in the same folder: `model.safetensors` and `tokenizer.json`. Nothing is downloaded automatically.

The part that is common to everything is taken out of each vector. That part was measured once, with varied phrases, texts, and images. Without this, a meaningless name such as `file_1` seemed to match any search, and a text always ranked ahead of a photo. The mean is in `centers/centers.bin`. To redo it with another model: `cargo run --release -p rookery-indexer --example make_centers -- MODEL_FOLDER VARIED_IMAGES_FOLDER`, which uses `Model::without_centers` and `Vector::unit`.

Each vector has 768 one-byte numbers. The first 256 stay in memory and choose 500 candidates. All 768 decide the order.

To measure on your Mac: `cargo run --release -p rookery-indexer --example measure -- MODEL_FOLDER IMAGE_FOLDER`, after `cargo build --release -p rookery-indexer`.
