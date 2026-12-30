// Stands in for the program that connects an agent with the brush of the goose.
import { connect } from 'node:net';

const [port, token] = process.env.GOOSE_EASEL.split(' ');
const easel = connect(Number(port), '127.0.0.1');
easel.write(`${token}\n`);
process.stdin.pipe(easel).pipe(process.stdout);
