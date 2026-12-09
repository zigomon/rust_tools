use ml_dsa::{
    signature::{Keypair, Signer, Verifier},
    Generate, MlDsa65, SignatureEncoding, SigningKey,
};

fn main() {
    // 2. ML-DSA-65 の鍵ペア（秘密鍵・公開鍵）を生成
    let signing_key = SigningKey::<MlDsa65>::generate();
    let verifying_key = signing_key.verifying_key();

    // 署名対象のメッセージ
    let message = b"Hello, Post-Quantum Cryptography with ML-DSA!";

    // 3. 秘密鍵を使って署名を生成
    // (内部で乱数を用いるヘッジ付き署名がデフォルトで実行されます)
    let signature = signing_key.sign(message);

    println!("署名が生成されました (サイズ: {} bytes)", signature.to_bytes().len());

    // 4. 公開鍵を使って署名を検証
    match verifying_key.verify(message, &signature) {
        Ok(()) => println!("検証成功: 正当な署名です。"),
        Err(e) => eprintln!("検証失敗: 不正な署名または改ざんされたメッセージです ({:?})", e),
    }

    // 5. 改ざんされたメッセージでの検証テスト
    let tampered_message = b"Hello, Tampered Message!";
    assert!(verifying_key.verify(tampered_message, &signature).is_err());
    println!("改ざん検知テスト成功: 不正なメッセージは正しく拒否されました。");
}