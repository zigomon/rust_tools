use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use hkdf::Hkdf;
use ml_kem::{
    kem::{Decapsulate, Encapsulate, Kem},
    KeyExport, MlKem768,
};
use rand::{rng, Rng}; // ランダム数生成器とバイト列生成トレイトのインポート
use sha2::Sha256;

/// 共有秘密鍵 (IKM) から HKDF-SHA256 を用いて AES-256-GCM 用の 32 バイト鍵を導出する
fn derive_aes_key(shared_secret: &[u8], salt: &[u8], info: &[u8]) -> [u8; 32] {
    let hk = Hkdf::<Sha256>::new(Some(salt), shared_secret);
    let mut okm = [0u8; 32];
    hk.expand(info, &mut okm)
        .expect("32バイトは HKDF-SHA256 の最大出力長 (255 * 32 bytes) 以内のため失敗しない");
    okm
}

fn main() {
    let mut rng = rng();

    // 1. 【受信側 (Bob)】 鍵ペア（デカプセル化鍵: dk / カプセル化鍵: ek）の生成
    let (dk, ek) = MlKem768::generate_keypair_from_rng(&mut rng);

    // ネットワーク越しに送信するため、公開鍵 (ek) をバイト列にシリアライズ
    let ek_bytes = ek.to_bytes();
    println!("カプセル化鍵 (公開鍵) サイズ: {} bytes", ek_bytes.len()); // 1184 bytes

    // ------------------------------------------------------------------

    // 2. 【送信側 (Alice)】 受け取ったバイト列から公開鍵を復元し、カプセル化を実行
    let received_ek = <MlKem768 as Kem>::EncapsulationKey::new(&ek_bytes)
        .expect("公開鍵の復元に失敗しました");

    // 暗号文 (ct) と 共有秘密鍵 (shared_secret_alice) を生成
    let (ct, shared_secret_alice) = received_ek.encapsulate_with_rng(&mut rng);

    println!("暗号文 (Ciphertext) サイズ: {} bytes", ct.len()); // 1088 bytes

    // ------------------------------------------------------------------

    // 3. 【受信側 (Bob)】 暗号文 (ct) を受け取り、自身の秘密鍵 (dk) でデカプセル化を実行
    let shared_secret_bob = dk.decapsulate(&ct);

    // 4. 双方の共有秘密鍵が一致しているか検証
    assert_eq!(shared_secret_alice, shared_secret_bob);
    println!("共有秘密鍵の確立に成功！ (サイズ: {} bytes)", shared_secret_alice.len()); // 32 bytes

    // ------------------------------------------------------------------

    // 5. 【送信側 (Alice)】 共有秘密鍵 (32 bytes) から HKDF-SHA256 で AES-256-GCM 鍵を導出
    // Salt: 鍵導出のたびにランダム生成する公開の補助値（SHA-256 の出力長と同じ 32 bytes）
    //       秘密にする必要はなく、暗号文と一緒に受信側へ送る
    let mut salt = [0u8; 32];
    rng.fill_bytes(&mut salt);

    // Info: 導出鍵の用途やプロトコルを識別し、別用途との鍵混用を防ぐためのコンテキスト情報
    let info = b"ml-kem-768 aes-256-gcm";

    let alice_aes_key = derive_aes_key(shared_secret_alice.as_slice(), &salt, info);
    println!("AES-256-GCM 鍵の導出完了 (サイズ: {} bytes)", alice_aes_key.len());

    // 6. 【送信側 (Alice)】 AES-256-GCM でメッセージを暗号化
    let plaintext = b"Hello, ML-KEM + HKDF + AES-GCM!";

    // Nonce: 暗号化ごとに一意な 12 bytes (96 bits) を生成する
    // 注意: 同じ AES-GCM 鍵で Nonce を再利用すると機密性・認証性が破綻するため厳禁
    let mut nonce_bytes = [0u8; 12];
    rng.fill_bytes(&mut nonce_bytes);
    let alice_nonce = Nonce::from_slice(&nonce_bytes);

    let alice_cipher = Aes256Gcm::new_from_slice(&alice_aes_key)
        .expect("32バイト鍵のため初期化に失敗しない");
    let encrypted_message = alice_cipher
        .encrypt(alice_nonce, plaintext.as_ref())
        .expect("暗号化に失敗しました");

    println!(
        "メッセージを暗号化しました (平文: {} bytes -> 暗号文+認証タグ: {} bytes)",
        plaintext.len(),
        encrypted_message.len()
    );

    // ------------------------------------------------------------------

    // 7. 【受信側 (Bob)】 受け取った salt・nonce・暗号文と自身の shared_secret_bob で復号
    let bob_aes_key = derive_aes_key(shared_secret_bob.as_slice(), &salt, info);
    let bob_cipher = Aes256Gcm::new_from_slice(&bob_aes_key)
        .expect("32バイト鍵のため初期化に失敗しない");
    let bob_nonce = Nonce::from_slice(&nonce_bytes);

    let decrypted_message = bob_cipher
        .decrypt(bob_nonce, encrypted_message.as_ref())
        .expect("復号または認証タグの検証に失敗しました");

    // 8. 復号結果が元の平文と一致するか検証
    assert_eq!(plaintext.as_slice(), decrypted_message.as_slice());
    println!(
        "復号に成功！ メッセージ: {}",
        String::from_utf8_lossy(&decrypted_message)
    );
}