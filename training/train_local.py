#!/usr/bin/env python3
"""
Local LoRA trainer + verifier for LiquidAI/LFM3-1.7B on the frozen
Roblox AI Harness v1.0 (Main + Ephemeral Worker, 13 tools).

Note: Works best on an NVIDIA CUDA GPU (e.g. GTX 1050 Ti / Colab T4).
Install deps:
    pip install "transformers>=4.48" peft trl datasets accelerate
"""
import json
from pathlib import Path

BASE_MODEL = "LiquidAI/LFM3-1.7B"
DATA_PATH = Path(__file__).parent / "merged_harness_v1.jsonl"
OUT_DIR = Path(__file__).parent / "out_lfm3_roblox_lora"


def main():
    import torch
    from datasets import Dataset
    from peft import LoraConfig, get_peft_model
    from transformers import AutoModelForCausalLM, AutoTokenizer, TrainingArguments
    from trl import SFTTrainer

    device_desc = "CUDA: " + torch.cuda.get_device_name(0) if torch.cuda.is_available() else "CPU"
    print(f"Using device: {device_desc}")
    print(f"Loading dataset: {DATA_PATH}")

    tokenizer = AutoTokenizer.from_pretrained(BASE_MODEL, trust_remote_code=True)
    if tokenizer.pad_token is None:
        tokenizer.pad_token = tokenizer.eos_token

    rows = []
    with DATA_PATH.open("r", encoding="utf-8") as f:
        for line in f:
            ex = json.loads(line)
            text = tokenizer.apply_chat_template(
                ex["messages"],
                tools=ex["tools"],
                tokenize=False,
                add_generation_prompt=False,
                enable_thinking=False,
            )
            rows.append({"text": text})

    ds = Dataset.from_list(rows)
    print(f"Loaded {len(ds)} examples")

    # GTX 1050 Ti (Pascal sm_61) has no fast FP16/BF16 — use FP32 on sm_61 or CPU
    use_bf16 = torch.cuda.is_available() and torch.cuda.is_bf16_supported()
    use_fp16 = torch.cuda.is_available() and not use_bf16 and torch.cuda.get_device_capability(0)[0] >= 7
    dtype = torch.bfloat16 if use_bf16 else (torch.float16 if use_fp16 else torch.float32)

    model = AutoModelForCausalLM.from_pretrained(
        BASE_MODEL,
        torch_dtype=dtype,
        device_map="auto" if torch.cuda.is_available() else None,
        trust_remote_code=True,
    )

    lora_cfg = LoraConfig(
        r=16,
        lora_alpha=32,
        lora_dropout=0.05,
        target_modules=["q_proj", "k_proj", "v_proj", "o_proj", "gate_proj", "up_proj", "down_proj"],
        bias="none",
        task_type="CAUSAL_LM",
    )
    model = get_peft_model(model, lora_cfg)
    model.print_trainable_parameters()

    trainer = SFTTrainer(
        model=model,
        train_dataset=ds,
        dataset_text_field="text",
        max_seq_length=1536,
        args=TrainingArguments(
            output_dir=str(OUT_DIR),
            per_device_train_batch_size=1,
            gradient_accumulation_steps=4,
            num_train_epochs=3,
            learning_rate=2e-4,
            lr_scheduler_type="cosine",
            warmup_ratio=0.05,
            logging_steps=1,
            save_strategy="epoch",
            bf16=use_bf16,
            fp16=use_fp16,
            report_to="none",
        ),
    )
    trainer.train()
    model.save_pretrained(OUT_DIR)
    tokenizer.save_pretrained(OUT_DIR)
    print(f"\nSaved LoRA adapter to: {OUT_DIR}")

    # Quick smoke verification
    print("\n--- Verification Prompt ---")
    sample = json.loads(DATA_PATH.read_text(encoding="utf-8").splitlines()[4])
    prompt = tokenizer.apply_chat_template(
        sample["messages"][:2],
        tools=sample["tools"],
        tokenize=False,
        add_generation_prompt=True,
        enable_thinking=False,
    )
    inputs = tokenizer(prompt, return_tensors="pt").to(model.device)
    with torch.no_grad():
        out = model.generate(**inputs, max_new_tokens=160, do_sample=False)
    print(tokenizer.decode(out[0][inputs.input_ids.shape[1]:], skip_special_tokens=False))
    print(
        "\nTo convert this LoRA for sidecar loading in Documents\\RobloxAIDebug\\models\\:\n"
        f"  python llama.cpp/convert_lora_to_gguf.py {OUT_DIR} --base {BASE_MODEL} --outfile roblox-lora-v1.gguf\n"
        "Then drop roblox-lora-v1.gguf into Documents\\RobloxAIDebug\\models\\ — the app auto-detects any *lora*.gguf!"
    )


if __name__ == "__main__":
    main()
